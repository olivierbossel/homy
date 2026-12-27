//! External calendars. A member connects an account (a CalDAV server, Google, Microsoft, or an
//! ICS link) and adds some of its calendars to Homy, as their own or the Family's. Their events
//! are stored in `events` like local ones, so the app, agents, reminders and devices treat them
//! the same.
//!
//! A sync sends what changed in Homy first (events marked `remote_dirty` by a trigger, and
//! deletions in `calendar_remote_deletes`), then reads the provider. The provider wins when both
//! changed.

pub mod caldav;
pub mod feed;
pub mod google;
pub mod microsoft;
pub mod xml;

/// Syncs one external calendar.
pub const SYNC_JOB: &str = "calendar.sync";

pub use crate::connections::oauth::{self, Endpoints, Providers, RemoteError};
pub mod zoom;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};
use utoipa::ToSchema;
use uuid::Uuid;

use super::calendars::{self as cals, Calendar, NewCalendar};
use super::dav;
use crate::{
    auth::{self, AuthContext},
    error::{Error, Result},
    members, new_id,
    secret::ServerKey,
    spaces::{Space, Viewer},
};

/// A calendar on the provider.
#[derive(Debug, Clone)]
pub struct RemoteCalendar {
    pub remote_id: String,
    pub name: String,
    /// `#rrggbb`, as the provider gives it.
    pub color: Option<String>,
    pub writable: bool,
}

/// A calendar object on the provider: where it is, its version, and its iCalendar text.
#[derive(Debug, Clone)]
pub struct RemoteObject {
    pub href: String,
    pub etag: Option<String>,
    pub ics: String,
}

/// A connected account.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
#[schema(as = CalendarAccount)]
pub struct Account {
    pub id: Uuid,
    /// `caldav`, `google`, `microsoft` or `ics`.
    pub provider: String,
    /// An email or a host.
    pub display: String,
    /// `ok`, `error`, or `reauth` (sign in again).
    pub status: String,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// A calendar of an account, and the Homy calendar it was added as.
#[derive(Debug, Serialize, ToSchema)]
pub struct RemoteCalendarEntry {
    pub remote_id: String,
    pub name: String,
    /// The nearest Homy color.
    pub color: String,
    pub writable: bool,
    pub calendar_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(as = CalendarProviders)]
pub struct Availability {
    pub google: bool,
    pub microsoft: bool,
    /// Zoom meeting links can be connected.
    pub zoom: bool,
    /// Invitations are emailed (the server has a mail server set up).
    pub email: bool,
}

pub async fn availability(db: &PgPool, p: &Providers) -> Result<Availability> {
    let registered: Vec<String> = sqlx::query_scalar("SELECT provider FROM oauth_providers")
        .fetch_all(db)
        .await?;
    let has = |name: &str| registered.iter().any(|r| r == name);
    Ok(Availability {
        google: p.google.is_some() || has("google"),
        microsoft: p.microsoft.is_some() || has("microsoft"),
        zoom: p.zoom.is_some(),
        email: false,
    })
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Credentials {
    Password {
        url: String,
        username: String,
        password: String,
    },
    OAuth {
        access_token: String,
        refresh_token: Option<String>,
        expires_at: i64,
    },
    Link {
        url: String,
    },
    /// The credentials are on a connected account.
    #[serde(skip)]
    Connection(Uuid),
}

/// What a calendar account held before connected accounts (adopted at startup).
pub(crate) enum Legacy {
    Password {
        url: String,
        username: String,
        password: String,
    },
    OAuth {
        access_token: String,
        refresh_token: Option<String>,
        expires_at: i64,
    },
}

pub(crate) fn legacy_credentials(key: &ServerKey, sealed: &[u8]) -> Option<Legacy> {
    match unseal(key, sealed).ok()? {
        Credentials::Password {
            url,
            username,
            password,
        } => Some(Legacy::Password {
            url,
            username,
            password,
        }),
        Credentials::OAuth {
            access_token,
            refresh_token,
            expires_at,
        } => Some(Legacy::OAuth {
            access_token,
            refresh_token,
            expires_at,
        }),
        _ => None,
    }
}

fn seal(key: &ServerKey, c: &Credentials) -> Vec<u8> {
    key.seal(&serde_json::to_vec(c).expect("credentials serialize"))
}

fn unseal(key: &ServerKey, sealed: &[u8]) -> Result<Credentials> {
    serde_json::from_slice(&key.open(sealed)?)
        .map_err(|_| Error::validation("unreadable calendar account"))
}

const ACCOUNT_COLUMNS: &str = "id, provider, display, status, last_error, created_at";

// ---------------------------------------------------------------- accounts

/// My connected accounts.
pub async fn list_accounts(db: &PgPool, ctx: &AuthContext) -> Result<Vec<Account>> {
    Ok(sqlx::query_as(&format!(
        "SELECT {ACCOUNT_COLUMNS} FROM calendar_accounts
         WHERE household_id = $1 AND user_id = $2 ORDER BY created_at"
    ))
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .fetch_all(db)
    .await?)
}

async fn own_account(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<AccountRow> {
    sqlx::query_as(
        "SELECT id, household_id, user_id, provider, display, connection_id, credentials
         FROM calendar_accounts WHERE id = $1 AND household_id = $2 AND user_id = $3",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("calendar account"))
}

/// Remove an account: its calendars leave Homy (nothing changes on the provider). An account
/// of a connection loses its calendar service; an ICS subscription goes.
pub async fn delete_account(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    let row = own_account(db, ctx, id).await?;
    if let Some(c) = row.connection_id {
        return crate::connections::unlink(db, c, crate::connections::catalog::Service::Calendar)
            .await;
    }
    let mut tx = db.begin().await?;
    syncing(&mut tx).await?;
    sqlx::query("DELETE FROM calendar_accounts WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

async fn insert_account(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    provider: &str,
    display: &str,
    creds: &Credentials,
) -> Result<Account> {
    Ok(sqlx::query_as(&format!(
        "INSERT INTO calendar_accounts (id, household_id, user_id, provider, display, credentials)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING {ACCOUNT_COLUMNS}"
    ))
    .bind(new_id())
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(provider)
    .bind(display.chars().take(200).collect::<String>())
    .bind(seal(key, creds))
    .fetch_one(db)
    .await?)
}

/// Refuse an address on a private network when the installation doesn't allow them
/// (Installation → "private networks", shared with storages and mailboxes).
pub async fn check_address(db: &PgPool, url: &str) -> Result<()> {
    let allowed: bool =
        sqlx::query_scalar("SELECT storage_private_networks FROM instance_settings")
            .fetch_one(db)
            .await?;
    if allowed {
        return Ok(());
    }
    let u =
        reqwest::Url::parse(url.trim()).map_err(|_| Error::validation("not a valid address"))?;
    let port = u.port_or_known_default().unwrap_or(443);
    let host = u
        .host_str()
        .ok_or_else(|| Error::validation("not a valid address"))?;
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    let ips: Vec<std::net::IpAddr> = match bare.parse::<std::net::IpAddr>() {
        Ok(ip) => vec![ip],
        Err(_) => tokio::net::lookup_host((bare, port))
            .await
            .map_err(|_| Error::validation(format!("can't find the host {host}")))?
            .map(|a| a.ip())
            .collect(),
    };
    if ips
        .iter()
        .any(|ip| crate::storage::locations::is_private(*ip))
    {
        return Err(Error::validation(format!(
            "{host} is on a private network, which this installation doesn't allow"
        )));
    }
    Ok(())
}

/// Log in to a CalDAV server and find its calendars; refuses one without any.
pub(crate) async fn check_caldav(
    db: &PgPool,
    p: &Providers,
    url: &str,
    username: &str,
    password: &str,
) -> Result<()> {
    check_address(db, url).await?;
    let client = caldav::Client {
        http: &p.http,
        auth: caldav::Auth::Basic {
            username: username.to_string(),
            password: password.to_string(),
        },
    };
    let found = client.discover(url).await.map_err(|e| match e {
        RemoteError::Auth => Error::validation("the server refused this user name and password"),
        e => Error::from(e),
    })?;
    if found.is_empty() {
        return Err(Error::validation("no calendars on this account"));
    }
    Ok(())
}

/// The calendar account of a connection: made the first time, kept after.
pub(crate) async fn link_account(
    db: &PgPool,
    ctx: &AuthContext,
    connection_id: Uuid,
    provider: &str,
    display: &str,
) -> Result<Uuid> {
    let display: String = display.chars().take(200).collect();
    if let Some(id) = sqlx::query_scalar::<_, Uuid>(
        "UPDATE calendar_accounts SET provider = $2, display = $3, status = 'ok', last_error = NULL
         WHERE connection_id = $1 RETURNING id",
    )
    .bind(connection_id)
    .bind(provider)
    .bind(&display)
    .fetch_optional(db)
    .await?
    {
        return Ok(id);
    }
    let id = new_id();
    sqlx::query(
        "INSERT INTO calendar_accounts (id, household_id, user_id, provider, display, connection_id)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(provider)
    .bind(&display)
    .bind(connection_id)
    .execute(db)
    .await?;
    Ok(id)
}

/// A connection's calendars leave Homy (nothing changes on the provider).
pub(crate) async fn unlink_account(db: &PgPool, connection_id: Uuid) -> Result<()> {
    let mut tx = db.begin().await?;
    syncing(&mut tx).await?;
    sqlx::query("DELETE FROM calendar_accounts WHERE connection_id = $1")
        .bind(connection_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewIcsCalendar {
    /// `https://` or `webcal://` link to an `.ics` file.
    pub url: String,
    pub name: String,
    pub color: Option<String>,
    pub space: Option<Space>,
}

/// Subscribe to an ICS link as a read-only calendar.
pub async fn add_ics(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    manager: bool,
    input: NewIcsCalendar,
) -> Result<Calendar> {
    let url = feed::normalize(&input.url)?;
    check_address(db, &url).await?;
    let (text, _) = feed::fetch(&p.http, &url, None)
        .await?
        .ok_or_else(|| Error::validation("the link answered nothing"))?;
    feed::split(&text)?;
    let host = reqwest::Url::parse(&url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_default();
    let account = insert_account(db, key, ctx, "ics", &host, &Credentials::Link { url }).await?;
    let made = create_linked(
        db,
        ctx,
        manager,
        &account.id,
        "ics",
        "feed",
        true,
        NewCalendar {
            name: input.name,
            color: input.color,
            space: input.space,
            agent_access: None,
            default_reminders: None,
        },
    )
    .await;
    let cal = match made {
        Ok(c) => c,
        Err(e) => {
            sqlx::query("DELETE FROM calendar_accounts WHERE id = $1")
                .bind(account.id)
                .execute(db)
                .await?;
            return Err(e);
        }
    };
    sync_calendar(db, p, key, cal.id).await?;
    cals::get(db, &Viewer::of(ctx), cal.id).await
}

#[allow(clippy::too_many_arguments)]
async fn create_linked(
    db: &PgPool,
    ctx: &AuthContext,
    manager: bool,
    account_id: &Uuid,
    source: &str,
    remote_id: &str,
    read_only: bool,
    input: NewCalendar,
) -> Result<Calendar> {
    let v = Viewer::of(ctx);
    let cal = cals::create(db, &v, manager, input).await?;
    sqlx::query(
        "UPDATE calendars SET source = $2, account_id = $3, remote_id = $4, read_only = $5
         WHERE id = $1",
    )
    .bind(cal.id)
    .bind(source)
    .bind(account_id)
    .bind(remote_id)
    .bind(read_only)
    .execute(db)
    .await?;
    cals::get(db, &v, cal.id).await
}

/// The calendars of one of my accounts, and which are already in Homy.
pub async fn remote_calendars(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    account_id: Uuid,
) -> Result<Vec<RemoteCalendarEntry>> {
    let mut s = Session::open(db, p, key, own_account(db, ctx, account_id).await?).await?;
    let list = s.calendars().await?;
    let added: HashMap<String, Uuid> = sqlx::query_as::<_, (String, Uuid)>(
        "SELECT remote_id, id FROM calendars WHERE account_id = $1 AND remote_id IS NOT NULL",
    )
    .bind(account_id)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    Ok(list
        .into_iter()
        .map(|c| RemoteCalendarEntry {
            calendar_id: added.get(&c.remote_id).copied(),
            color: cals::color_from_hex(c.color.as_deref()).to_string(),
            remote_id: c.remote_id,
            name: c.name,
            writable: c.writable,
        })
        .collect())
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AddRemoteCalendar {
    pub remote_id: String,
    /// Defaults to the remote calendar's name.
    pub name: Option<String>,
    pub color: Option<String>,
    /// Mine by default; Family needs the owner or an admin.
    pub space: Option<Space>,
}

/// Add one calendar of an account to Homy, and read its events.
pub async fn add_remote(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    manager: bool,
    account_id: Uuid,
    input: AddRemoteCalendar,
) -> Result<Calendar> {
    let row = own_account(db, ctx, account_id).await?;
    let provider = row.provider.clone();
    let mut s = Session::open(db, p, key, row).await?;
    let remote = s
        .calendars()
        .await?
        .into_iter()
        .find(|c| c.remote_id == input.remote_id)
        .ok_or_else(|| Error::not_found("remote calendar"))?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM calendars WHERE account_id = $1 AND remote_id = $2)",
    )
    .bind(account_id)
    .bind(&remote.remote_id)
    .fetch_one(db)
    .await?;
    if exists {
        return Err(Error::Conflict("this calendar is already in Homy".into()));
    }
    let cal = create_linked(
        db,
        ctx,
        manager,
        &account_id,
        &provider,
        &remote.remote_id,
        !remote.writable,
        NewCalendar {
            name: input
                .name
                .filter(|n| !n.trim().is_empty())
                .unwrap_or(remote.name),
            color: input.color.or(Some(
                cals::color_from_hex(remote.color.as_deref()).to_string(),
            )),
            space: Some(input.space.unwrap_or(Space::Mine)),
            agent_access: None,
            default_reminders: None,
        },
    )
    .await?;
    // A first sync that fails leaves the calendar with its error; it retries later.
    let _ = sync_calendar(db, p, key, cal.id).await;
    cals::get(db, &Viewer::of(ctx), cal.id).await
}

/// Sync every calendar of one of my accounts now.
pub async fn sync_account(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    account_id: Uuid,
) -> Result<()> {
    own_account(db, ctx, account_id).await?;
    let ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM calendars WHERE account_id = $1")
        .bind(account_id)
        .fetch_all(db)
        .await?;
    for id in ids {
        let _ = sync_calendar(db, p, key, id).await;
    }
    Ok(())
}

/// Queue a sync of each external calendar that is due: with changes to send, or not synced for 15
/// minutes. Syncs don't pile up while they are paused or behind one another.
pub async fn queue_due(db: &PgPool) -> Result<usize> {
    let due: Vec<(Uuid, Uuid)> = sqlx::query_as(&format!(
        "SELECT c.id, c.household_id FROM calendars c
         JOIN calendar_accounts a ON a.id = c.account_id
         JOIN households o ON o.id = c.household_id
         WHERE a.status <> 'reauth' AND NOT ('calendar' = ANY(o.disabled_apps)) AND {} AND (
             c.synced_at IS NULL OR c.synced_at < now() - interval '15 minutes'
             OR EXISTS (SELECT 1 FROM events e WHERE e.calendar_id = c.id AND e.remote_dirty)
             OR EXISTS (SELECT 1 FROM calendar_remote_deletes d WHERE d.calendar_id = c.id))
         ORDER BY c.synced_at NULLS FIRST LIMIT 50",
        homy_jobs::may_queue(SYNC_JOB, "c.household_id", "calendar_id", "c.id")
    ))
    .fetch_all(db)
    .await?;
    for (id, household_id) in &due {
        let job = homy_jobs::NewJob::new(SYNC_JOB, serde_json::json!({ "calendar_id": id }));
        homy_jobs::enqueue(db, job.household(*household_id)).await?;
    }
    Ok(due.len())
}

/// The scheduled sync of one calendar. A problem with the account is saved on the calendar, which
/// shows it, and tried again in 15 minutes: it isn't a failure of the job.
pub async fn run_sync(db: &PgPool, p: &Providers, key: &ServerKey, id: Uuid) -> Result<()> {
    let synced_at = "SELECT synced_at FROM calendars WHERE id = $1";
    let before: Option<Option<DateTime<Utc>>> = sqlx::query_scalar(synced_at)
        .bind(id)
        .fetch_optional(db)
        .await?;
    // Removed while the job waited.
    let Some(before) = before else {
        return Ok(());
    };
    match sync_calendar(db, p, key, id).await {
        Ok(()) => Ok(()),
        Err(e @ Error::Internal(_)) => Err(e),
        Err(e) => {
            tracing::debug!(calendar = %id, error = %e, "calendar sync failed");
            // It failed before it reached the account.
            sqlx::query(
                "UPDATE calendars SET synced_at = now(), sync_error = $2
                 WHERE id = $1 AND synced_at IS NOT DISTINCT FROM $3",
            )
            .bind(id)
            .bind(e.to_string())
            .bind(before)
            .execute(db)
            .await?;
            Ok(())
        }
    }
}

/// Sync the household's external calendars the member sees that are over a few minutes old;
/// called when someone opens the calendar. Not while syncs are paused or turned off.
pub async fn refresh_stale(db: &PgPool, p: &Providers, key: &ServerKey, v: &Viewer) -> Result<()> {
    let ids: Vec<Uuid> = sqlx::query_scalar(&format!(
        "SELECT c.id FROM calendars c JOIN calendar_accounts a ON a.id = c.account_id
         WHERE c.household_id = $1 AND {} AND a.status <> 'reauth' AND {}
           AND (c.synced_at IS NULL OR c.synced_at < now() - interval '3 minutes')",
        Viewer::sql("c.space_id", 2),
        homy_jobs::may_queue(SYNC_JOB, "c.household_id", "calendar_id", "c.id")
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    for id in ids {
        let _ = sync_calendar(db, p, key, id).await;
    }
    Ok(())
}

// ---------------------------------------------------------------- sync

#[derive(sqlx::FromRow)]
struct AccountRow {
    id: Uuid,
    household_id: Uuid,
    user_id: Uuid,
    provider: String,
    #[allow(dead_code)]
    display: String,
    connection_id: Option<Uuid>,
    credentials: Option<Vec<u8>>,
}

/// The member's newest account of `provider` and a fresh access token for it; `None` without
/// one. A refused refresh asks the member to sign in again.
pub(crate) async fn member_token(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    provider: &str,
) -> Result<Option<String>> {
    let account: Option<AccountRow> = sqlx::query_as(
        "SELECT id, household_id, user_id, provider, display, connection_id, credentials
         FROM calendar_accounts WHERE household_id = $1 AND user_id = $2 AND provider = $3
         ORDER BY created_at DESC LIMIT 1",
    )
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(provider)
    .fetch_optional(db)
    .await?;
    let Some(account) = account else {
        return Ok(None);
    };
    let id = account.id;
    let mut session = Session::open(db, p, key, account).await?;
    match session.token().await {
        Ok(t) => Ok(Some(t)),
        Err(RemoteError::Auth) => {
            sqlx::query("UPDATE calendar_accounts SET status = 'reauth' WHERE id = $1")
                .bind(id)
                .execute(db)
                .await?;
            Err(Error::validation("sign in to this account again"))
        }
        Err(e) => Err(e.into()),
    }
}

/// Writes made by the sync aren't sent back to the provider.
async fn syncing(tx: &mut sqlx::PgConnection) -> Result<()> {
    sqlx::query("SELECT set_config('homy.syncing', 'on', true)")
        .execute(&mut *tx)
        .await?;
    Ok(())
}

struct Session<'a> {
    db: &'a PgPool,
    p: &'a Providers,
    key: &'a ServerKey,
    account: AccountRow,
    creds: Credentials,
}

/// Where a calendar's objects are on its provider.
enum Place<'a> {
    Dav(caldav::Client<'a>, String),
    Graph(String, String),
    Feed(String),
}

impl<'a> Session<'a> {
    async fn open(
        db: &'a PgPool,
        p: &'a Providers,
        key: &'a ServerKey,
        account: AccountRow,
    ) -> Result<Self> {
        let creds = match (account.connection_id, &account.credentials) {
            (Some(id), _) => {
                let c = crate::connections::load(db, key, id).await?;
                match c.creds {
                    crate::connections::Credentials::Password { username, password } => {
                        Credentials::Password {
                            url: c.servers.caldav.unwrap_or_default(),
                            username,
                            password,
                        }
                    }
                    crate::connections::Credentials::Oauth { .. } => Credentials::Connection(id),
                }
            }
            (None, Some(sealed)) => unseal(key, sealed)?,
            (None, None) => return Err(Error::validation("this account has no credentials")),
        };
        Ok(Session {
            db,
            p,
            key,
            account,
            creds,
        })
    }

    /// A valid OAuth access token, refreshed when it is about to expire.
    async fn token(&mut self) -> std::result::Result<String, RemoteError> {
        if let Credentials::Connection(id) = &self.creds {
            return crate::connections::tokens::access_token(
                self.db,
                self.p,
                self.key,
                *id,
                crate::connections::catalog::Service::Calendar,
            )
            .await;
        }
        let Credentials::OAuth {
            access_token,
            refresh_token,
            expires_at,
        } = &self.creds
        else {
            return Err(RemoteError::Other("not an OAuth account".into()));
        };
        if *expires_at > Utc::now().timestamp() + 60 {
            return Ok(access_token.clone());
        }
        let refresh = refresh_token.clone().ok_or(RemoteError::Auth)?;
        let app = self
            .p
            .oauth_app(self.db, self.key, &self.account.provider)
            .await
            .map_err(|e| RemoteError::Other(e.to_string()))?;
        let url = self.p.token_url(&self.account.provider, &app);
        let t = oauth::refresh(&self.p.http, &url, &app, &refresh).await?;
        self.creds = Credentials::OAuth {
            access_token: t.access_token.clone(),
            refresh_token: t.refresh_token.or(Some(refresh)),
            expires_at: t.expires_at,
        };
        sqlx::query("UPDATE calendar_accounts SET credentials = $2 WHERE id = $1")
            .bind(self.account.id)
            .bind(seal(self.key, &self.creds))
            .execute(self.db)
            .await
            .map_err(|e| RemoteError::Other(e.to_string()))?;
        Ok(t.access_token)
    }

    async fn calendars(&mut self) -> std::result::Result<Vec<RemoteCalendar>, RemoteError> {
        match (self.account.provider.as_str(), &self.creds) {
            (
                "caldav",
                Credentials::Password {
                    url,
                    username,
                    password,
                },
            ) => {
                caldav::Client {
                    http: &self.p.http,
                    auth: caldav::Auth::Basic {
                        username: username.clone(),
                        password: password.clone(),
                    },
                }
                .discover(url)
                .await
            }
            ("google", _) => {
                let t = self.token().await?;
                google::calendars(&self.p.http, &self.p.endpoints, &t).await
            }
            ("microsoft", _) => {
                let t = self.token().await?;
                microsoft::calendars(&self.p.http, &self.p.endpoints, &t).await
            }
            _ => Ok(vec![]),
        }
    }

    async fn place(&mut self, remote_id: &str) -> std::result::Result<Place<'a>, RemoteError> {
        let http = &self.p.http;
        // Addresses members typed are checked again on each sync (DNS can change).
        match (self.account.provider.as_str(), &self.creds) {
            ("caldav", Credentials::Password { url, .. }) | ("ics", Credentials::Link { url }) => {
                check_address(self.db, url)
                    .await
                    .map_err(|e| RemoteError::Other(e.to_string()))?;
            }
            _ => {}
        }
        Ok(match (self.account.provider.as_str(), &self.creds) {
            (
                "caldav",
                Credentials::Password {
                    username, password, ..
                },
            ) => Place::Dav(
                caldav::Client {
                    http,
                    auth: caldav::Auth::Basic {
                        username: username.clone(),
                        password: password.clone(),
                    },
                },
                remote_id.to_string(),
            ),
            ("google", _) => {
                let t = self.token().await?;
                Place::Dav(
                    caldav::Client {
                        http,
                        auth: caldav::Auth::Bearer(t),
                    },
                    google::collection(&self.p.endpoints, remote_id),
                )
            }
            ("microsoft", _) => Place::Graph(self.token().await?, remote_id.to_string()),
            ("ics", Credentials::Link { url }) => Place::Feed(url.clone()),
            _ => return Err(RemoteError::Other("unknown account".into())),
        })
    }
}

#[derive(sqlx::FromRow)]
struct Known {
    id: Uuid,
    dav_name: String,
    remote_href: String,
    remote_etag: Option<String>,
}

/// A safe object name for a provider's id.
fn object_name(href: &str) -> String {
    let last = href
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(href);
    let last = urlencoding_decode(last);
    let mut s: String = last
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@') {
                c
            } else {
                '_'
            }
        })
        .take(180)
        .collect();
    if s.is_empty() {
        s = new_id().to_string();
    }
    if !s.ends_with(".ics") {
        s.push_str(".ics");
    }
    s
}

fn urlencoding_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) =
                u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or(""), 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Send Homy's changes to the provider, then read the provider's. Records the outcome on the
/// calendar and the account.
pub async fn sync_calendar(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    calendar_id: Uuid,
) -> Result<()> {
    let row: Option<(Uuid, String, bool)> = sqlx::query_as(
        "SELECT account_id, coalesce(remote_id, ''), read_only OR source = 'ics' FROM calendars
         WHERE id = $1 AND account_id IS NOT NULL",
    )
    .bind(calendar_id)
    .fetch_optional(db)
    .await?;
    let Some((account_id, remote_id, read_only)) = row else {
        return Err(Error::not_found("external calendar"));
    };
    let account: AccountRow = sqlx::query_as(
        "SELECT id, household_id, user_id, provider, display, connection_id, credentials
         FROM calendar_accounts WHERE id = $1",
    )
    .bind(account_id)
    .fetch_one(db)
    .await?;
    let ctx = members::context(db, account.household_id, account.user_id).await?;
    ctx.apps.require(crate::apps::AppId::Calendar)?;
    let viewer = Viewer::of(&ctx);
    let cal = cals::get(db, &Viewer::system(account.household_id), calendar_id).await?;
    let provider = account.provider.clone();
    let mut s = Session::open(db, p, key, account).await?;

    let sync = async {
        let place = s.place(&remote_id).await?;
        if !read_only {
            push(db, p, &place, &cal).await?;
        }
        pull(db, p, &place, &viewer, &cal).await
    };
    homy_logs::set(|d| d.space_id = Some(cal.space_id));
    let outcome = homy_logs::outbound(&format!("calendar.{provider}"), "sync calendar", sync).await;

    let (status, error) = match &outcome {
        Ok(()) => ("ok", None),
        Err(RemoteError::Auth) => ("reauth", Some(RemoteError::Auth.to_string())),
        Err(e) => ("error", Some(e.to_string())),
    };
    sqlx::query("UPDATE calendars SET synced_at = now(), sync_error = $2 WHERE id = $1")
        .bind(calendar_id)
        .bind(&error)
        .execute(db)
        .await?;
    // A password account that is refused needs new details, like an expired sign-in.
    sqlx::query("UPDATE calendar_accounts SET status = $2, last_error = $3 WHERE id = $1")
        .bind(account_id)
        .bind(status)
        .bind(&error)
        .execute(db)
        .await?;
    outcome.map_err(Error::from)
}

/// Send deletions and changed events.
async fn push(
    db: &PgPool,
    p: &Providers,
    place: &Place<'_>,
    cal: &Calendar,
) -> std::result::Result<(), RemoteError> {
    let dbe = |e: sqlx::Error| RemoteError::Other(e.to_string());
    let gone: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT remote_href, remote_etag FROM calendar_remote_deletes WHERE calendar_id = $1",
    )
    .bind(cal.id)
    .fetch_all(db)
    .await
    .map_err(dbe)?;
    for (href, etag) in gone {
        let r = match place {
            Place::Dav(c, _) => c.delete(&href, etag.as_deref()).await,
            Place::Graph(t, _) => microsoft::delete(&p.http, &p.endpoints, t, &href).await,
            Place::Feed(_) => Ok(()),
        };
        match r {
            // Changed or not allowed there: it comes back with the read that follows.
            Ok(()) | Err(RemoteError::Precondition | RemoteError::Forbidden) => {}
            Err(e) => return Err(e),
        }
        sqlx::query(
            "DELETE FROM calendar_remote_deletes WHERE calendar_id = $1 AND remote_href = $2",
        )
        .bind(cal.id)
        .bind(&href)
        .execute(db)
        .await
        .map_err(dbe)?;
    }

    let dirty: Vec<(Uuid, String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT id, dav_name, remote_href, remote_etag FROM events
         WHERE calendar_id = $1 AND parent_id IS NULL AND remote_dirty",
    )
    .bind(cal.id)
    .fetch_all(db)
    .await
    .map_err(dbe)?;
    for (id, name, href, etag) in dirty {
        let obj = dav::get_many(db, cal.id, Some(std::slice::from_ref(&name)))
            .await
            .map_err(|e| RemoteError::Other(e.to_string()))?;
        let Some(obj) = obj.into_iter().next() else {
            continue;
        };
        let sent = match place {
            Place::Dav(c, collection) => {
                let target = match &href {
                    Some(h) => h.clone(),
                    None => reqwest::Url::parse(collection)
                        .and_then(|u| u.join(&oauth::urlencoding(&name)))
                        .map(|u| u.to_string())
                        .map_err(|_| RemoteError::Other("bad calendar address".into()))?,
                };
                c.put(&target, &obj.ics, href.as_ref().and(etag.as_deref()))
                    .await
                    .map(|tag| (target, tag))
            }
            Place::Graph(t, calendar) => {
                microsoft::put(
                    &p.http,
                    &p.endpoints,
                    t,
                    calendar,
                    href.as_deref(),
                    &obj.ics,
                )
                .await
            }
            Place::Feed(_) => continue,
        };
        let mut tx = db.begin().await.map_err(dbe)?;
        syncing(&mut tx)
            .await
            .map_err(|e| RemoteError::Other(e.to_string()))?;
        match sent {
            Ok((new_href, new_etag)) => {
                sqlx::query(
                    "UPDATE events SET remote_href = $2, remote_etag = $3, remote_dirty = false
                     WHERE id = $1",
                )
                .bind(id)
                .bind(&new_href)
                .bind(&new_etag)
                .execute(&mut *tx)
                .await
                .map_err(dbe)?;
            }
            // The provider's version wins: forget ours, so the read replaces it.
            Err(RemoteError::Precondition | RemoteError::Forbidden) => {
                sqlx::query(
                    "UPDATE events SET remote_etag = NULL, remote_dirty = false WHERE id = $1",
                )
                .bind(id)
                .execute(&mut *tx)
                .await
                .map_err(dbe)?;
            }
            // One event the provider can't take (a repeat it can't express) doesn't stop the rest.
            Err(RemoteError::Other(m)) if href.is_none() || m.contains("can't be saved") => {
                tracing::debug!(event = %id, error = %m, "event not sent");
                sqlx::query("UPDATE events SET remote_dirty = false WHERE id = $1")
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .map_err(dbe)?;
            }
            Err(e) => return Err(e),
        }
        tx.commit().await.map_err(dbe)?;
    }
    Ok(())
}

/// Read the provider's objects and replace what changed.
async fn pull(
    db: &PgPool,
    p: &Providers,
    place: &Place<'_>,
    v: &Viewer,
    cal: &Calendar,
) -> std::result::Result<(), RemoteError> {
    let dbe = |e: sqlx::Error| RemoteError::Other(e.to_string());
    let known: Vec<Known> = sqlx::query_as(
        "SELECT id, dav_name, remote_href, remote_etag FROM events
         WHERE calendar_id = $1 AND parent_id IS NULL AND remote_href IS NOT NULL",
    )
    .bind(cal.id)
    .fetch_all(db)
    .await
    .map_err(dbe)?;
    let by_href: HashMap<&str, &Known> =
        known.iter().map(|k| (k.remote_href.as_str(), k)).collect();
    let changed = |href: &str, etag: &Option<String>| {
        by_href
            .get(href)
            .is_none_or(|k| k.remote_etag.is_none() || k.remote_etag != *etag)
    };

    let (present, objects): (HashSet<String>, Vec<RemoteObject>) = match place {
        Place::Dav(c, collection) => {
            let list = c.list(collection).await?;
            let wanted: Vec<String> = list
                .iter()
                .filter(|(h, e)| changed(h, e))
                .map(|(h, _)| h.clone())
                .collect();
            let objs = if wanted.is_empty() {
                vec![]
            } else {
                c.fetch(collection, &wanted).await?
            };
            (list.into_iter().map(|(h, _)| h).collect(), objs)
        }
        Place::Graph(t, calendar) => {
            let all = microsoft::objects(&p.http, &p.endpoints, t, calendar).await?;
            let present = all.iter().map(|o| o.href.clone()).collect();
            (
                present,
                all.into_iter()
                    .filter(|o| changed(&o.href, &o.etag))
                    .collect(),
            )
        }
        Place::Feed(url) => {
            let (text, _) = feed::fetch(&p.http, url, None)
                .await?
                .ok_or_else(|| RemoteError::Other("the link answered nothing".into()))?;
            let all = feed::split(&text)?;
            let present = all.iter().map(|o| o.href.clone()).collect();
            (
                present,
                all.into_iter()
                    .filter(|o| changed(&o.href, &o.etag))
                    .collect(),
            )
        }
    };

    for o in objects {
        let name = by_href
            .get(o.href.as_str())
            .map(|k| k.dav_name.clone())
            .unwrap_or_else(|| object_name(&o.href));
        let mut tx = db.begin().await.map_err(dbe)?;
        syncing(&mut tx)
            .await
            .map_err(|e| RemoteError::Other(e.to_string()))?;
        let stored = dav::put_in(
            &mut tx,
            v,
            cal,
            &name,
            &o.ics,
            &dav::Preconditions::default(),
        )
        .await;
        match stored {
            Ok(_) => {
                sqlx::query(
                    "UPDATE events SET remote_href = $3, remote_etag = $4, remote_dirty = false
                     WHERE calendar_id = $1 AND dav_name = $2 AND parent_id IS NULL",
                )
                .bind(cal.id)
                .bind(&name)
                .bind(&o.href)
                .bind(&o.etag)
                .execute(&mut *tx)
                .await
                .map_err(dbe)?;
                tx.commit().await.map_err(dbe)?;
            }
            // An object Homy can't read (or a UID used twice) is skipped, not fatal.
            Err(e) => {
                tracing::debug!(href = %o.href, error = %e, "remote object skipped");
                tx.rollback().await.map_err(dbe)?;
            }
        }
    }

    let removed: Vec<Uuid> = known
        .iter()
        .filter(|k| !present.contains(&k.remote_href))
        .map(|k| k.id)
        .collect();
    if !removed.is_empty() {
        let mut tx = db.begin().await.map_err(dbe)?;
        syncing(&mut tx)
            .await
            .map_err(|e| RemoteError::Other(e.to_string()))?;
        sqlx::query("DELETE FROM events WHERE id = ANY($1)")
            .bind(&removed)
            .execute(&mut *tx)
            .await
            .map_err(dbe)?;
        tx.commit().await.map_err(dbe)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- OAuth

#[derive(Debug, Deserialize, ToSchema)]
pub struct OAuthStart {
    /// The address the app reaches this server at; the provider sends the browser back to
    /// `<server_url>/api/calendar/oauth/callback`, which must be registered with it.
    pub server_url: String,
    /// Where to send the member once connected (the app's Calendar page).
    pub return_to: String,
    /// Sign an existing account in again.
    pub account_id: Option<Uuid>,
    /// Microsoft: also allow creating Teams meetings (work and school accounts).
    #[serde(default)]
    pub teams: bool,
}

/// Start connecting a Google or Microsoft account: the provider's sign-in page.
pub async fn oauth_start(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    provider: &str,
    input: OAuthStart,
) -> Result<String> {
    super::profiles::Server::parse(&input.server_url)?;
    let redirect_uri = format!(
        "{}/api/calendar/oauth/callback",
        input.server_url.trim().trim_end_matches('/')
    );
    // Google and Microsoft calendars are connected accounts.
    if provider != "zoom" {
        let connection_id = match input.account_id {
            Some(id) => own_account(db, ctx, id).await?.connection_id,
            None => None,
        };
        let r = crate::connections::sign_in::start(
            db,
            p,
            key,
            ctx,
            provider,
            "calendar",
            &redirect_uri,
            crate::connections::sign_in::StartSignIn {
                services: vec![crate::connections::catalog::Service::Calendar],
                return_to: Some(input.return_to.trim().to_string()),
                connection_id,
                teams: input.teams,
                ..Default::default()
            },
        )
        .await?;
        return Ok(r.url);
    }
    let app = p.oauth_app(db, key, provider).await?;
    if let Some(id) = input.account_id {
        own_account(db, ctx, id).await?;
    }
    let return_to = input.return_to.trim();
    if !(return_to.starts_with("https://")
        || return_to.starts_with("http://")
        || return_to.starts_with("homy://")
        || return_to.starts_with("tauri://"))
    {
        return Err(Error::validation("return_to must be an app address"));
    }
    let (state, hash) = auth::generate_token("hos_");
    let (verifier, _) = auth::generate_token("");
    sqlx::query(
        "INSERT INTO calendar_oauth_states
            (state_hash, household_id, user_id, provider, verifier, redirect_uri, return_to,
             account_id, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(hash)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(provider)
    .bind(&verifier)
    .bind(&redirect_uri)
    .bind(return_to)
    .bind(input.account_id)
    .bind(Utc::now() + Duration::minutes(15))
    .execute(db)
    .await?;
    sqlx::query("DELETE FROM calendar_oauth_states WHERE expires_at < now()")
        .execute(db)
        .await?;
    let challenge = oauth::challenge(&verifier);
    Ok(zoom::authorize_url(
        &p.endpoints,
        &app,
        &redirect_uri,
        &state,
        &challenge,
    ))
}

/// The provider sent the browser back: store the account. Returns where to send the browser,
/// with `calendarAccount=<id>` or `calendarError=<message>`.
pub async fn oauth_finish(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    state: &str,
    code: Option<&str>,
    error: Option<&str>,
) -> Result<String> {
    #[derive(sqlx::FromRow)]
    struct Pending {
        household_id: Uuid,
        user_id: Uuid,
        provider: String,
        verifier: String,
        redirect_uri: String,
        return_to: String,
        account_id: Option<Uuid>,
    }
    let pending: Option<Pending> = sqlx::query_as(
        "DELETE FROM calendar_oauth_states WHERE state_hash = $1 AND expires_at > now()
         RETURNING household_id, user_id, provider, verifier, redirect_uri, return_to, account_id",
    )
    .bind(auth::hash_token(state))
    .fetch_optional(db)
    .await?;
    // Google and Microsoft: a connected-account sign-in.
    let Some(pending) = pending else {
        let f = crate::connections::sign_in::finish(db, p, key, state, code, error).await?;
        let calendar = f.outcome.as_ref().ok().and_then(|d| d.calendar_account_id);
        let param = if f.origin == "calendar" {
            "calendarAccount"
        } else {
            "connection"
        };
        let id = if f.origin == "calendar" {
            calendar
        } else {
            None
        };
        return f
            .back(param, id)
            .ok_or_else(|| Error::validation("this sign-in has nowhere to go back to"));
    };
    let back = |param: &str, value: &str| {
        let sep = if pending.return_to.contains('?') {
            '&'
        } else {
            '?'
        };
        format!(
            "{}{sep}{param}={}",
            pending.return_to,
            oauth::urlencoding(value)
        )
    };
    let result = async {
        if let Some(e) = error {
            return Err(Error::validation(format!("sign-in cancelled ({e})")));
        }
        let code = code.ok_or_else(|| Error::validation("no sign-in code"))?;
        let app = p.oauth_app(db, key, &pending.provider).await?;
        let token_url = p.token_url(&pending.provider, &app);
        let t = oauth::exchange(
            &p.http,
            &token_url,
            &app,
            code,
            &pending.redirect_uri,
            &pending.verifier,
        )
        .await?;
        let email = match pending.provider.as_str() {
            "google" => google::email(&p.http, &p.endpoints, &t.access_token).await?,
            "zoom" => zoom::email(&p.http, &p.endpoints, &t.access_token).await?,
            _ => microsoft::email(&p.http, &p.endpoints, &t.access_token).await?,
        };
        let creds = Credentials::OAuth {
            access_token: t.access_token,
            refresh_token: t.refresh_token,
            expires_at: t.expires_at,
        };
        let id = match pending.account_id {
            Some(id) => {
                sqlx::query(
                    "UPDATE calendar_accounts SET credentials = $2, display = $3, status = 'ok',
                            last_error = NULL WHERE id = $1",
                )
                .bind(id)
                .bind(seal(key, &creds))
                .bind(&email)
                .execute(db)
                .await?;
                id
            }
            None => {
                let ctx = members::context(db, pending.household_id, pending.user_id).await?;
                ctx.apps.require(crate::apps::AppId::Calendar)?;
                insert_account(db, key, &ctx, &pending.provider, &email, &creds)
                    .await?
                    .id
            }
        };
        Ok::<Uuid, Error>(id)
    }
    .await;
    Ok(match result {
        // A Zoom account only makes meeting links: no calendars to pick.
        Ok(id) if pending.provider == "zoom" => back("meetingAccount", &id.to_string()),
        Ok(id) => back("calendarAccount", &id.to_string()),
        Err(e) => back("calendarError", &e.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_names_are_safe() {
        assert_eq!(object_name("https://x/cal/abc%20d.ics"), "abc_d.ics");
        assert_eq!(object_name("AAMkAD/x+y=="), "x_y__.ics");
        assert_eq!(
            object_name("event-1@example.org"),
            "event-1@example.org.ics"
        );
    }
}
