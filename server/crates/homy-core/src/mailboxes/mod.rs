//! Members' email addresses: Homy reads new messages over IMAP and hands what matches a monitor to
//! the app that handles it. An address and what was picked up from it belong to one member only.

pub mod folders;
pub mod imap;

use crate::models::Models;
use crate::{
    Error, Result, Stores,
    ai::AiDefaults,
    apps::{
        AppId, AppSet,
        money::bank::{self, StatementReceived},
    },
    auth::AuthContext,
    connections::{self, MailServer, oauth::Providers},
    inbox::{self, Incoming},
    members::{self, Profile},
    new_id,
};
use bytes::Bytes;
use chrono::{DateTime, Utc};
pub use folders::MailFolder;
use homy_logs::{Entry, Level};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgPool, types::Json};
use std::net::IpAddr;
use utoipa::ToSchema;
use uuid::Uuid;

pub const POLL_JOB: &str = "mailbox.poll";
/// Messages read per check, oldest first.
const BATCH: usize = 50;
/// Minutes between checks, and after a failed one.
const EVERY_MINUTES: i32 = 5;
const AFTER_ERROR_MINUTES: i32 = 60;

// ---------------------------------------------------------------- monitors

/// The kind that takes messages with an invitation to an event, and only these.
pub const INVITATIONS: &str = "invitations";
/// The longest calendar part read from a message.
const MAX_INVITATION: usize = 256 * 1024;

/// A kind of message to pick up, and the app that handles it. The order is the priority when a
/// message matches several monitors.
pub const KINDS: &[(&str, AppId)] = &[
    (INVITATIONS, AppId::Calendar),
    ("bank_statements", AppId::Money),
    ("bills", AppId::Money),
    ("documents", AppId::Documents),
];

/// The kinds a member can monitor with these apps.
pub fn kinds(apps: AppSet) -> Vec<&'static str> {
    KINDS
        .iter()
        .filter(|(_, app)| apps.contains(*app))
        .map(|(k, _)| *k)
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Monitor {
    /// `invitations`, `bank_statements`, `bills` or `documents`.
    pub kind: String,
    /// Comma-separated words, one of which must be in the sender's address or name. Empty: any.
    #[serde(default)]
    pub from: String,
    /// Comma-separated words, one of which must be in the subject. Empty: any.
    #[serde(default)]
    pub subject: String,
}

fn any_word(list: &str, text: &str) -> bool {
    let text = text.to_lowercase();
    let mut words = list
        .split(',')
        .map(|w| w.trim().to_lowercase())
        .filter(|w| !w.is_empty())
        .peekable();
    words.peek().is_none() || words.any(|w| text.contains(&w))
}

impl Monitor {
    pub fn matches(&self, sender: &str, subject: &str) -> bool {
        any_word(&self.from, sender) && any_word(&self.subject, subject)
    }
}

/// The monitor that handles a message: the first matching one, by kind priority, among kinds on.
pub fn pick<'a>(
    monitors: &'a [Monitor],
    on: &[&str],
    sender: &str,
    subject: &str,
    invitation: bool,
) -> Option<&'a Monitor> {
    KINDS
        .iter()
        .filter(|(k, _)| on.contains(k) && (invitation || *k != INVITATIONS))
        .find_map(|(k, _)| {
            monitors
                .iter()
                .find(|m| m.kind == *k && m.matches(sender, subject))
        })
}

pub(crate) fn check_monitors(monitors: &[Monitor], apps: AppSet) -> Result<()> {
    if monitors.len() > 10 {
        return Err(Error::validation("at most 10 monitors per address"));
    }
    let on = kinds(apps);
    for m in monitors {
        if !KINDS.iter().any(|(k, _)| *k == m.kind) {
            return Err(Error::validation(format!(
                "unknown monitor kind {}",
                m.kind
            )));
        }
        if !on.contains(&m.kind.as_str()) {
            return Err(Error::validation(format!(
                "{} needs its app turned on",
                m.kind
            )));
        }
        if m.from.len() > 300 || m.subject.len() > 300 {
            return Err(Error::validation("filters are too long"));
        }
    }
    Ok(())
}

pub(crate) fn check_lookback(days: i32) -> Result<()> {
    if (0..=365).contains(&days) {
        Ok(())
    } else {
        Err(Error::validation("look back between 0 and 365 days"))
    }
}

// ---------------------------------------------------------------- store

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Mailbox {
    pub id: Uuid,
    /// The connected account this address reads with.
    pub connection_id: Option<Uuid>,
    /// `imap`, `google` or `microsoft`.
    pub provider: String,
    pub address: String,
    pub host: String,
    pub port: i32,
    pub tls: bool,
    pub username: String,
    pub folder: String,
    #[schema(value_type = Vec<Monitor>)]
    pub monitors: Json<Vec<Monitor>>,
    pub lookback_days: i32,
    pub paused: bool,
    pub last_error: Option<String>,
    pub last_checked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Mailboxes {
    pub mailboxes: Vec<Mailbox>,
    /// The kinds this member can monitor.
    pub kinds: Vec<String>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateMailbox {
    pub monitors: Option<Vec<Monitor>>,
    pub folder: Option<String>,
    /// A new password (IMAP addresses); the connection is tested first.
    pub password: Option<String>,
    pub paused: Option<bool>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct MailboxMessage {
    pub id: Uuid,
    pub sent_at: Option<DateTime<Utc>>,
    pub sender: String,
    pub subject: String,
    pub kind: String,
    /// `handled`, `ignored` (nothing to pick up) or `failed`.
    pub status: String,
    /// Inbox items made from the attachments.
    pub items: Vec<Uuid>,
    /// Bank statements read from the attachments.
    #[schema(value_type = Vec<StatementReceived>)]
    pub statements: Json<Vec<StatementReceived>>,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
}

const COLUMNS: &str = "id, connection_id, provider, address, host, port, tls, username, folder, monitors, \
     lookback_days, paused, last_error, last_checked_at, created_at";

pub async fn list(db: &PgPool, ctx: &AuthContext) -> Result<Mailboxes> {
    let mailboxes = sqlx::query_as::<_, Mailbox>(&format!(
        "SELECT {COLUMNS} FROM mailboxes WHERE household_id = $1 AND user_id = $2 ORDER BY created_at"
    ))
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .fetch_all(db)
    .await?;
    Ok(Mailboxes {
        mailboxes,
        kinds: if ctx.policy.profile == Profile::Guest {
            vec![]
        } else {
            kinds(ctx.apps).into_iter().map(String::from).collect()
        },
    })
}

/// One of the member's own addresses; others' answer 404.
pub async fn get(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<Mailbox> {
    sqlx::query_as::<_, Mailbox>(&format!(
        "SELECT {COLUMNS} FROM mailboxes WHERE id = $1 AND household_id = $2 AND user_id = $3"
    ))
    .bind(id)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("email address"))
}

fn is_private(ip: IpAddr) -> bool {
    crate::storage::locations::is_private(ip)
}

/// Refuse hosts the installation doesn't allow; a plain connection only to this machine.
pub(crate) async fn check_host(db: &PgPool, host: &str, port: u16, tls: bool) -> Result<()> {
    if host.is_empty() || host.len() > 253 || host.contains(['/', ' ', '@']) {
        return Err(Error::validation("enter the mail server's host name"));
    }
    let addrs: Vec<IpAddr> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| Error::validation(format!("can't find the host {host}")))?
        .map(|a| a.ip())
        .collect();
    if !tls && !addrs.iter().all(|ip| ip.is_loopback()) {
        return Err(Error::validation(
            "a connection without TLS is only allowed to this machine",
        ));
    }
    let private_ok: bool =
        sqlx::query_scalar("SELECT storage_private_networks FROM instance_settings")
            .fetch_one(db)
            .await?;
    if !private_ok && addrs.iter().any(|ip| is_private(*ip)) {
        return Err(Error::validation(format!(
            "{host} is on a private network, which this installation doesn't allow"
        )));
    }
    Ok(())
}

/// Log in and open the folder, within the time limit.
pub(crate) async fn probe(
    host: &str,
    port: u16,
    tls: bool,
    login: imap::Login<'_>,
    folder: &str,
) -> Result<imap::Folder> {
    let run = async {
        let mut session = imap::connect(host, port, tls, login).await?;
        let f = imap::select(&mut session, folder).await;
        imap::logout(session).await;
        f
    };
    tokio::time::timeout(imap::TIMEOUT, run)
        .await
        .map_err(|_| Error::validation("the mail server didn't answer in time"))?
        .map_err(Error::validation)
}

/// A server as the member typed it: host, port and TLS (only to this machine without it).
pub(crate) fn clean_server(s: &MailServer) -> Result<(String, u16, bool)> {
    let host = s.host.trim().to_lowercase();
    let port = u16::try_from(s.port)
        .ok()
        .filter(|p| *p > 0)
        .ok_or_else(|| Error::validation("the port isn't valid"))?;
    let local = matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1");
    Ok((host, port, s.tls || !local))
}

fn clean_folder(folder: Option<&str>) -> Result<String> {
    let f = folder
        .map(str::trim)
        .filter(|f| !f.is_empty())
        .unwrap_or("INBOX");
    if f.len() > 200 || f.contains(['\r', '\n', '"']) {
        return Err(Error::validation("the folder name isn't valid"));
    }
    Ok(f.to_string())
}

fn clean_address(address: &str) -> Result<String> {
    let a = address.trim().to_lowercase();
    if a.len() < 3 || a.len() > 254 || !a.contains('@') || a.contains([' ', '\r', '\n']) {
        return Err(Error::validation("enter a valid email address"));
    }
    Ok(a)
}

/// Where the first check starts: with no look back, after the newest message now.
fn start_uid(lookback_days: i32, folder: &imap::Folder) -> Option<i64> {
    (lookback_days == 0).then_some(i64::from(folder.newest))
}

pub(crate) struct LinkMailbox<'a> {
    pub connection_id: Uuid,
    pub household_id: Uuid,
    pub user_id: Uuid,
    pub provider: &'a str,
    pub address: &'a str,
    pub host: &'a str,
    pub port: u16,
    pub tls: bool,
    pub username: &'a str,
    pub lookback_days: i32,
    pub monitors: &'a [Monitor],
    /// The inbox as the connection test found it.
    pub folder: Option<imap::Folder>,
}

/// The mailbox of a connection: made the first time, kept after. Another connection's address
/// can't be taken over.
pub(crate) async fn link(db: &PgPool, m: LinkMailbox<'_>) -> Result<Uuid> {
    let address = clean_address(m.address)?;
    let current: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, connection_id FROM mailboxes
         WHERE connection_id = $1
            OR (household_id = $2 AND user_id = $3 AND lower(address) = $4)
         ORDER BY (connection_id = $1) DESC NULLS LAST LIMIT 1",
    )
    .bind(m.connection_id)
    .bind(m.household_id)
    .bind(m.user_id)
    .bind(&address)
    .fetch_optional(db)
    .await?;
    if let Some((id, conn)) = current {
        if conn.is_some_and(|c| c != m.connection_id) {
            return Err(Error::Conflict(
                "this address is already connected with another account".into(),
            ));
        }
        sqlx::query(
            "UPDATE mailboxes SET connection_id = $2, provider = $3, host = $4, port = $5,
                 tls = $6, username = $7, secret = NULL, paused = false, last_error = NULL,
                 next_check_at = now()
             WHERE id = $1",
        )
        .bind(id)
        .bind(m.connection_id)
        .bind(m.provider)
        .bind(m.host)
        .bind(i32::from(m.port))
        .bind(m.tls)
        .bind(m.username)
        .execute(db)
        .await?;
        queue(db, m.household_id, id).await?;
        return Ok(id);
    }
    let id = new_id();
    sqlx::query(
        "INSERT INTO mailboxes (id, household_id, user_id, connection_id, provider, address, host,
             port, tls, username, monitors, lookback_days, uid_validity, last_uid)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
    )
    .bind(id)
    .bind(m.household_id)
    .bind(m.user_id)
    .bind(m.connection_id)
    .bind(m.provider)
    .bind(&address)
    .bind(m.host)
    .bind(i32::from(m.port))
    .bind(m.tls)
    .bind(m.username)
    .bind(Json(m.monitors))
    .bind(m.lookback_days)
    .bind(m.folder.map(|f| i64::from(f.uid_validity)))
    .bind(m.folder.and_then(|f| start_uid(m.lookback_days, &f)))
    .execute(db)
    .await?;
    queue(db, m.household_id, id).await?;
    Ok(id)
}

pub async fn update(
    db: &PgPool,
    p: &Providers,
    stores: &Stores,
    ctx: &AuthContext,
    id: Uuid,
    input: UpdateMailbox,
) -> Result<Mailbox> {
    let current = get(db, ctx, id).await?;
    if let Some(m) = &input.monitors {
        check_monitors(m, ctx.apps)?;
    }
    let folder = match &input.folder {
        Some(f) => Some(clean_folder(Some(f))?),
        None => None,
    };
    let mut secret = None;
    if let Some(password) = input.password.as_deref().filter(|p| !p.is_empty()) {
        if current.provider != "imap" {
            return Err(Error::validation("sign in again to renew this address"));
        }
        match current.connection_id {
            // The connection tests it on every service it serves.
            Some(c) => {
                connections::update(
                    db,
                    p,
                    stores.key(),
                    ctx,
                    c,
                    connections::UpdateConnection {
                        password: Some(password.to_string()),
                        ..Default::default()
                    },
                )
                .await?;
            }
            None => {
                let port = u16::try_from(current.port).map_err(Error::internal)?;
                check_host(db, &current.host, port, current.tls).await?;
                probe(
                    &current.host,
                    port,
                    current.tls,
                    imap::Login::Password {
                        user: &current.username,
                        password,
                    },
                    folder.as_deref().unwrap_or(&current.folder),
                )
                .await?;
                secret = Some(stores.key().seal(password.as_bytes()));
            }
        }
    }
    let folder_changed = folder.as_ref().is_some_and(|f| *f != current.folder);
    sqlx::query(
        "UPDATE mailboxes SET
             monitors = coalesce($2, monitors),
             folder = coalesce($3, folder),
             secret = coalesce($4, secret),
             paused = coalesce($5, paused),
             -- A new folder starts again from its newest message.
             uid_validity = CASE WHEN $6 THEN NULL ELSE uid_validity END,
             last_uid = CASE WHEN $6 THEN NULL ELSE last_uid END,
             lookback_days = CASE WHEN $6 THEN 0 ELSE lookback_days END,
             last_error = CASE WHEN $4 IS NOT NULL OR $7 THEN NULL ELSE last_error END,
             next_check_at = CASE WHEN $4 IS NOT NULL OR $5 = false THEN now() ELSE next_check_at END
         WHERE id = $1",
    )
    .bind(id)
    .bind(input.monitors.as_ref().map(Json))
    .bind(folder)
    .bind(secret)
    .bind(input.paused)
    .bind(folder_changed)
    .bind(input.password.is_some())
    .execute(db)
    .await?;
    get(db, ctx, id).await
}

pub async fn messages(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<Vec<MailboxMessage>> {
    get(db, ctx, id).await?;
    Ok(sqlx::query_as::<_, MailboxMessage>(
        "SELECT id, sent_at, sender, subject, kind, status, items, statements, error, created_at
         FROM mailbox_messages WHERE mailbox_id = $1 ORDER BY created_at DESC, uid DESC LIMIT 50",
    )
    .bind(id)
    .fetch_all(db)
    .await?)
}

/// Check an address now: a member asked, or just added it.
pub(crate) async fn queue(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<()> {
    homy_jobs::enqueue(
        db,
        homy_jobs::NewJob::new(POLL_JOB, json!({ "mailbox_id": id }))
            .household(household_id)
            .requested(),
    )
    .await?;
    Ok(())
}

/// Queue a check for each address that is due, and move its next check ahead. Checks don't pile up
/// while they are paused, or behind one that still waits.
pub async fn queue_due(db: &PgPool) -> Result<usize> {
    let due: Vec<(Uuid, Uuid)> = sqlx::query_as(&format!(
        "UPDATE mailboxes m SET next_check_at = now() + interval '{EVERY_MINUTES} minutes'
         WHERE NOT m.paused AND m.next_check_at <= now() AND {}
         RETURNING m.id, m.household_id",
        homy_jobs::may_queue(POLL_JOB, "m.household_id", "mailbox_id", "m.id")
    ))
    .fetch_all(db)
    .await?;
    for (id, household_id) in &due {
        queue(db, *household_id, *id).await?;
    }
    Ok(due.len())
}

// ---------------------------------------------------------------- checking an address

const ROW: &str = "household_id, user_id, provider, address, host, port, tls, username, \
    connection_id, secret, folder, monitors, lookback_days, uid_validity, last_uid, paused";

#[derive(FromRow)]
struct Row {
    household_id: Uuid,
    user_id: Uuid,
    provider: String,
    address: String,
    host: String,
    port: i32,
    tls: bool,
    username: String,
    connection_id: Option<Uuid>,
    secret: Option<Vec<u8>>,
    folder: String,
    monitors: Json<Vec<Monitor>>,
    lookback_days: i32,
    uid_validity: Option<i64>,
    last_uid: Option<i64>,
    paused: bool,
}

/// What a check did.
#[derive(Debug, Default, PartialEq)]
pub struct Checked {
    pub read: usize,
    pub picked: usize,
}

/// Check one address: read new messages and hand matching ones to their app. A connection or
/// login problem is saved on the address (and checked again an hour later), not returned.
#[allow(clippy::too_many_arguments)]
pub async fn poll(
    db: &PgPool,
    p: &Providers,
    stores: &Stores,
    ai: &AiDefaults,
    models: Option<&Models>,
    max_bytes: usize,
    id: Uuid,
) -> Result<Checked> {
    let Some(row) = sqlx::query_as::<_, Row>(&format!("SELECT {ROW} FROM mailboxes WHERE id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await?
    else {
        return Ok(Checked::default());
    };
    if row.paused {
        return Ok(Checked::default());
    }
    let ctx = match members::context(db, row.household_id, row.user_id).await {
        Ok(c) => c,
        // No longer a member: stop checking.
        Err(Error::NotFound(_)) | Err(Error::Forbidden(_)) => {
            sqlx::query("UPDATE mailboxes SET paused = true WHERE id = $1")
                .bind(id)
                .execute(db)
                .await?;
            return Ok(Checked::default());
        }
        Err(e) => return Err(e),
    };
    let on = if ctx.policy.profile == Profile::Guest {
        vec![]
    } else {
        kinds(ctx.apps)
    };
    match read_new(db, p, stores, ai, models, max_bytes, id, &row, &ctx, &on).await {
        Ok(done) => {
            Entry::new(Level::Info, "service.call", "mail: check")
                .with("service", "mail")
                .with("operation", "check")
                .with("mailbox_id", id.to_string())
                .with("read", done.read)
                .record();
            sqlx::query(
                "UPDATE mailboxes SET last_error = NULL, last_checked_at = now() WHERE id = $1",
            )
            .bind(id)
            .execute(db)
            .await?;
            Ok(done)
        }
        Err(Problem::Mail(msg)) => {
            Entry::new(
                Level::Warn,
                "service.failed",
                format!("mail: check failed: {msg}"),
            )
            .code("service")
            .with("service", "mail")
            .with("operation", "check")
            .with("mailbox_id", id.to_string())
            .record();
            sqlx::query(&format!(
                "UPDATE mailboxes SET last_error = $2, last_checked_at = now(),
                     next_check_at = now() + interval '{AFTER_ERROR_MINUTES} minutes'
                 WHERE id = $1"
            ))
            .bind(id)
            .bind(msg)
            .execute(db)
            .await?;
            Ok(Checked::default())
        }
        Err(Problem::Homy(e)) => Err(e),
    }
}

enum Problem {
    /// The mail server or the sign-in: shown on the address.
    Mail(String),
    Homy(Error),
}

impl From<Error> for Problem {
    fn from(e: Error) -> Self {
        Problem::Homy(e)
    }
}

impl From<sqlx::Error> for Problem {
    fn from(e: sqlx::Error) -> Self {
        Problem::Homy(e.into())
    }
}

/// Log in to an address with its connected account's credentials (or its own, before adoption).
async fn open(
    db: &PgPool,
    p: &Providers,
    stores: &Stores,
    row: &Row,
) -> std::result::Result<imap::Session, Problem> {
    let key = stores.key();
    let (secret, oauth) = match row.connection_id {
        Some(c) => {
            let conn = connections::load(db, key, c)
                .await
                .map_err(|e| Problem::Mail(e.to_string()))?;
            match conn.creds {
                connections::Credentials::Password { password, .. } => (password, false),
                connections::Credentials::Oauth { .. } => {
                    let t = connections::tokens::access_token(
                        db,
                        p,
                        key,
                        c,
                        connections::catalog::Service::Mail,
                    )
                    .await
                    .map_err(|e| Problem::Mail(format!("sign in again: {e}")))?;
                    (t, true)
                }
            }
        }
        // Not adopted yet (the server adopts older addresses when it starts).
        None => {
            let sealed = row
                .secret
                .as_deref()
                .ok_or_else(|| Problem::Mail("this address has no password".into()))?;
            let s = String::from_utf8(key.open(sealed).map_err(|e| Problem::Mail(e.to_string()))?)
                .map_err(|_| Problem::Mail("the stored password can't be read".into()))?;
            if row.provider != "imap" {
                return Err(Problem::Mail("sign in again to renew this address".into()));
            }
            (s, false)
        }
    };
    let login = if oauth {
        imap::Login::XOAuth2 {
            user: &row.username,
            token: &secret,
        }
    } else {
        imap::Login::Password {
            user: &row.username,
            password: &secret,
        }
    };
    let port = u16::try_from(row.port).map_err(Error::internal)?;
    if let Err(Error::Validation(m)) = check_host(db, &row.host, port, row.tls).await {
        return Err(Problem::Mail(m));
    }
    tokio::time::timeout(
        imap::TIMEOUT,
        imap::connect(&row.host, port, row.tls, login),
    )
    .await
    .map_err(|_| Problem::Mail("the mail server didn't answer in time".into()))?
    .map_err(Problem::Mail)
}

/// The folders of one of the member's own addresses, asked from its mail server.
pub async fn list_folders(
    db: &PgPool,
    p: &Providers,
    stores: &Stores,
    ctx: &AuthContext,
    id: Uuid,
) -> Result<Vec<MailFolder>> {
    get(db, ctx, id).await?;
    let row: Row = sqlx::query_as(&format!("SELECT {ROW} FROM mailboxes WHERE id = $1"))
        .bind(id)
        .fetch_one(db)
        .await?;
    let mut session = open(db, p, stores, &row).await.map_err(|e| match e {
        Problem::Mail(m) => Error::validation(m),
        Problem::Homy(e) => e,
    })?;
    let listed = tokio::time::timeout(imap::TIMEOUT, imap::folders(&mut session)).await;
    imap::logout(session).await;
    let listed = listed
        .map_err(|_| Error::validation("the mail server didn't answer in time"))?
        .map_err(Error::validation)?;
    Ok(folders::tree(listed))
}

#[allow(clippy::too_many_arguments)]
async fn read_new(
    db: &PgPool,
    p: &Providers,
    stores: &Stores,
    ai: &AiDefaults,
    models: Option<&Models>,
    max_bytes: usize,
    id: Uuid,
    row: &Row,
    ctx: &AuthContext,
    on: &[&str],
) -> std::result::Result<Checked, Problem> {
    let mut session = open(db, p, stores, row).await?;
    let result = read_session(
        db,
        stores,
        ai,
        models,
        max_bytes,
        id,
        row,
        ctx,
        on,
        &mut session,
    )
    .await;
    imap::logout(session).await;
    result
}

#[allow(clippy::too_many_arguments)]
async fn read_session(
    db: &PgPool,
    stores: &Stores,
    ai: &AiDefaults,
    models: Option<&Models>,
    max_bytes: usize,
    id: Uuid,
    row: &Row,
    ctx: &AuthContext,
    on: &[&str],
    session: &mut imap::Session,
) -> std::result::Result<Checked, Problem> {
    let folder = imap::select(session, &row.folder)
        .await
        .map_err(Problem::Mail)?;
    let validity = i64::from(folder.uid_validity);
    let restart = row.uid_validity.is_some_and(|v| v != validity);
    // The folder was rebuilt, or there's nothing to look back on: start after its newest message.
    if restart || (row.last_uid.is_none() && row.lookback_days == 0) {
        sqlx::query("UPDATE mailboxes SET uid_validity = $2, last_uid = $3 WHERE id = $1")
            .bind(id)
            .bind(validity)
            .bind(i64::from(folder.newest))
            .execute(db)
            .await?;
        return Ok(Checked::default());
    }
    let uids = match row.last_uid {
        Some(last) => imap::uids_after(session, u32::try_from(last).unwrap_or(u32::MAX)).await,
        None => {
            let since = Utc::now().date_naive() - chrono::Days::new(row.lookback_days as u64);
            imap::uids_since(session, since).await
        }
    }
    .map_err(Problem::Mail)?;
    sqlx::query("UPDATE mailboxes SET uid_validity = $2 WHERE id = $1")
        .bind(id)
        .bind(validity)
        .execute(db)
        .await?;
    let mut done = Checked::default();
    for uid in uids.into_iter().take(BATCH) {
        let raw = imap::fetch(session, uid).await.map_err(Problem::Mail)?;
        if let Some(raw) = raw
            && handle(
                db, stores, ai, models, max_bytes, id, row, ctx, on, uid, validity, &raw,
            )
            .await?
        {
            done.picked += 1;
        }
        done.read += 1;
        sqlx::query(
            "UPDATE mailboxes SET last_uid = GREATEST(coalesce(last_uid, 0), $2) WHERE id = $1",
        )
        .bind(id)
        .bind(i64::from(uid))
        .execute(db)
        .await?;
    }
    Ok(done)
}

/// An attachment worth sending on.
pub struct Attachment {
    pub filename: String,
    pub mime: String,
    pub bytes: Bytes,
}

/// The parts of a message the apps care about.
pub struct Parsed {
    pub message_id: Option<String>,
    pub sent_at: Option<DateTime<Utc>>,
    pub sender: String,
    pub subject: String,
    pub attachments: Vec<Attachment>,
    /// The calendar part that asks something: an invitation, its change or its cancellation.
    pub invitation: Option<String>,
}

const ACCEPTED: &[(&str, &str)] = &[
    ("application/pdf", "pdf"),
    ("image/jpeg", "jpg"),
    ("image/png", "png"),
    ("image/webp", "webp"),
    ("image/heic", "heic"),
    ("image/heif", "heif"),
    ("application/xml", "xml"),
    ("text/xml", "xml"),
    ("text/csv", "csv"),
    ("application/x-ofx", "ofx"),
];

fn mime_of(content_type: Option<&str>, filename: &str) -> Option<&'static str> {
    if let Some(ct) = content_type
        && let Some((m, _)) = ACCEPTED.iter().find(|(m, _)| m.eq_ignore_ascii_case(ct))
    {
        return Some(m);
    }
    // Banks often send `application/octet-stream`: go by the extension.
    let ext = filename.rsplit_once('.')?.1.to_lowercase();
    let ext = if ext == "jpeg" {
        "jpg".to_string()
    } else {
        ext
    };
    ACCEPTED.iter().find(|(_, e)| *e == ext).map(|(m, _)| *m)
}

/// The first calendar part with a method that concerns a guest. Mail apps send it beside the text or
/// attached, or both.
fn invitation(msg: &mail_parser::Message<'_>) -> Option<String> {
    msg.parts().find_map(|part| {
        let calendar = part.content_type().is_some_and(|c| {
            matches!(
                (
                    c.ctype().to_ascii_lowercase().as_str(),
                    c.subtype().map(str::to_ascii_lowercase).as_deref()
                ),
                ("text", Some("calendar")) | ("application", Some("ics"))
            )
        }) || part
            .attachment_name()
            .is_some_and(|n| n.to_lowercase().ends_with(".ics"));
        if !calendar {
            return None;
        }
        let bytes = part.decoded();
        if bytes.len() > MAX_INVITATION {
            return None;
        }
        let text = String::from_utf8_lossy(&bytes).into_owned();
        text.lines()
            .filter_map(|l| l.trim().split_once(':'))
            .any(|(k, v)| {
                k.eq_ignore_ascii_case("METHOD")
                    && ["REQUEST", "CANCEL"]
                        .iter()
                        .any(|m| v.trim().eq_ignore_ascii_case(m))
            })
            .then_some(text)
    })
}

pub fn parse(raw: &[u8], max_bytes: usize) -> Option<Parsed> {
    let msg = mail_parser::MessageParser::default().parse(raw)?;
    let sender = msg
        .from()
        .and_then(|f| f.first())
        .map(|m| match (m.name(), m.address()) {
            (Some(n), Some(a)) => format!("{n} <{a}>"),
            (None, Some(a)) => a.to_string(),
            (Some(n), None) => n.to_string(),
            (None, None) => String::new(),
        })
        .unwrap_or_default();
    let mut attachments = Vec::new();
    for (i, part) in msg.attachments().enumerate() {
        if part.is_message() || part.is_multipart() {
            continue;
        }
        let ct = part.content_type().map(|c| match c.subtype() {
            Some(s) => format!("{}/{}", c.ctype(), s),
            None => c.ctype().to_string(),
        });
        let name = part
            .attachment_name()
            .map(|n| n.trim().replace(['/', '\\'], "_"))
            .filter(|n| !n.is_empty());
        let Some(mime) = mime_of(ct.as_deref(), name.as_deref().unwrap_or("")) else {
            continue;
        };
        let bytes = part.decoded();
        if bytes.is_empty() || bytes.len() > max_bytes {
            continue;
        }
        let ext = ACCEPTED
            .iter()
            .find(|(m, _)| *m == mime)
            .map(|(_, e)| *e)
            .unwrap_or("bin");
        attachments.push(Attachment {
            filename: name.unwrap_or_else(|| format!("attachment-{}.{ext}", i + 1)),
            mime: mime.to_string(),
            bytes: Bytes::copy_from_slice(&bytes),
        });
    }
    Some(Parsed {
        message_id: msg
            .message_id()
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty()),
        sent_at: msg
            .date()
            .and_then(|d| DateTime::from_timestamp(d.to_timestamp(), 0)),
        sender,
        subject: msg.subject().unwrap_or("").trim().to_string(),
        attachments,
        invitation: invitation(&msg),
    })
}

/// Handle one message; whether a monitor picked it up.
#[allow(clippy::too_many_arguments)]
async fn handle(
    db: &PgPool,
    stores: &Stores,
    ai: &AiDefaults,
    models: Option<&Models>,
    max_bytes: usize,
    mailbox_id: Uuid,
    row: &Row,
    ctx: &AuthContext,
    on: &[&str],
    uid: u32,
    validity: i64,
    raw: &[u8],
) -> std::result::Result<bool, Problem> {
    let Some(msg) = parse(raw, max_bytes) else {
        return Ok(false);
    };
    let Some(monitor) = pick(
        &row.monitors,
        on,
        &msg.sender,
        &msg.subject,
        msg.invitation.is_some(),
    ) else {
        return Ok(false);
    };
    let message_id = msg
        .message_id
        .clone()
        .unwrap_or_else(|| format!("{}:{validity}:{uid}", row.address));
    // Claim the message: a message is handled once, even by two checks at the same time.
    let claimed: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO mailbox_messages (id, mailbox_id, uid, message_id, sent_at, sender, subject, kind, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'handled')
         ON CONFLICT (mailbox_id, message_id) DO NOTHING RETURNING id",
    )
    .bind(new_id())
    .bind(mailbox_id)
    .bind(i64::from(uid))
    .bind(&message_id)
    .bind(msg.sent_at)
    .bind(truncate(&msg.sender, 300))
    .bind(truncate(&msg.subject, 300))
    .bind(&monitor.kind)
    .fetch_optional(db)
    .await?;
    let Some(record) = claimed else {
        return Ok(false);
    };
    let (status, done, error) = match to_app(db, stores, ai, models, ctx, &monitor.kind, &msg).await
    {
        Ok(done) if done.is_empty() => ("ignored", done, None),
        Ok(done) => ("handled", done, None),
        Err(e) => ("failed", Handled::default(), Some(e.to_string())),
    };
    sqlx::query(
        "UPDATE mailbox_messages SET status = $2, items = $3, statements = $4, error = $5,
             invitations = $6
         WHERE id = $1",
    )
    .bind(record)
    .bind(status)
    .bind(&done.items)
    .bind(Json(&done.statements))
    .bind(error)
    .bind(&done.invitations)
    .execute(db)
    .await?;
    Ok(true)
}

fn truncate(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// What the app made of a message.
#[derive(Default)]
struct Handled {
    items: Vec<Uuid>,
    statements: Vec<StatementReceived>,
    invitations: Vec<Uuid>,
}

impl Handled {
    fn is_empty(&self) -> bool {
        self.items.is_empty() && self.statements.is_empty() && self.invitations.is_empty()
    }
}

/// Hand a message to the app of its monitor kind.
async fn to_app(
    db: &PgPool,
    stores: &Stores,
    ai: &AiDefaults,
    models: Option<&Models>,
    ctx: &AuthContext,
    kind: &str,
    msg: &Parsed,
) -> Result<Handled> {
    match kind {
        INVITATIONS => Ok(Handled {
            invitations: inbox::invitations::receive(db, ctx, msg).await?,
            ..Default::default()
        }),
        "bank_statements" => Ok(Handled {
            statements: bank::from_email(db, stores, ai, models, ctx, msg).await?,
            ..Default::default()
        }),
        "bills" | "documents" => Ok(Handled {
            items: to_inbox(db, stores, ctx, msg).await?,
            ..Default::default()
        }),
        other => Err(Error::internal(format!("no handler for {other}"))),
    }
}

/// Each PDF or image becomes an inbox item of the member, read and filed like any other.
pub async fn to_inbox(
    db: &PgPool,
    stores: &Stores,
    ctx: &AuthContext,
    msg: &Parsed,
) -> Result<Vec<Uuid>> {
    let note = truncate(&format!("Email from {}: {}", msg.sender, msg.subject), 500);
    let mut items = Vec::new();
    for a in msg
        .attachments
        .iter()
        .filter(|a| a.mime == "application/pdf" || a.mime.starts_with("image/"))
    {
        let item = inbox::receive(
            db,
            stores,
            ctx.household_id,
            ctx.user_id,
            Incoming {
                filename: a.filename.clone(),
                mime: Some(a.mime.clone()),
                bytes: a.bytes.clone(),
                source: "email".into(),
                note: note.clone(),
            },
        )
        .await?;
        items.push(item.id);
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(kind: &str, from: &str, subject: &str) -> Monitor {
        Monitor {
            kind: kind.into(),
            from: from.into(),
            subject: subject.into(),
        }
    }

    #[test]
    fn filters() {
        let bills = m("bills", "assura, swisscom", "");
        assert!(bills.matches("Assura <factures@assura.ch>", "Votre facture"));
        assert!(bills.matches("noreply@swisscom.com", ""));
        assert!(!bills.matches("shop@migros.ch", "Facture"));
        assert!(m("documents", "", "").matches("anyone", "anything"));
        assert!(m("bills", "", "facture,rechnung").matches("x", "Ihre Rechnung Dezember"));
        assert!(!m("bills", " , ", "facture").matches("x", "hello"));
    }

    #[test]
    fn bills_before_documents() {
        let monitors = vec![m("documents", "", ""), m("bills", "assura", "")];
        let on = ["bills", "documents"];
        assert_eq!(
            pick(&monitors, &on, "assura@x.ch", "s", false)
                .unwrap()
                .kind,
            "bills"
        );
        assert_eq!(
            pick(&monitors, &on, "bank@x.ch", "s", false).unwrap().kind,
            "documents"
        );
        assert_eq!(
            pick(&monitors, &["documents"], "assura@x.ch", "s", false)
                .unwrap()
                .kind,
            "documents"
        );
        assert!(pick(&monitors, &[], "assura@x.ch", "s", false).is_none());
        // Only what carries an invitation, before anything else.
        let monitors = vec![m("documents", "", ""), m(INVITATIONS, "", "")];
        let on = [INVITATIONS, "documents"];
        assert_eq!(
            pick(&monitors, &on, "ana@x.ch", "s", true).unwrap().kind,
            INVITATIONS
        );
        assert_eq!(
            pick(&monitors, &on, "ana@x.ch", "s", false).unwrap().kind,
            "documents"
        );
    }

    #[test]
    fn kinds_follow_apps() {
        assert_eq!(
            kinds(AppSet::all()),
            vec!["invitations", "bank_statements", "bills", "documents"]
        );
        assert_eq!(
            kinds(AppSet::all().without(&["money", "calendar"])),
            vec!["documents"]
        );
        assert!(check_monitors(&[m("bills", "", "")], AppSet::all().without(&["money"])).is_err());
        assert!(check_monitors(&[m("photos", "", "")], AppSet::all()).is_err());
    }

    #[test]
    fn attachments_by_type_or_extension() {
        let raw = b"From: Assura <factures@assura.ch>\r\nSubject: Facture\r\nMessage-ID: <a1@assura.ch>\r\n\
Date: Tue, 22 Dec 2026 10:00:00 +0100\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"b\"\r\n\r\n\
--b\r\nContent-Type: text/plain\r\n\r\nBonjour\r\n\
--b\r\nContent-Type: application/octet-stream; name=\"facture.pdf\"\r\nContent-Disposition: attachment; filename=\"facture.pdf\"\r\nContent-Transfer-Encoding: base64\r\n\r\nJVBERi0xLjQK\r\n\
--b\r\nContent-Type: application/zip; name=\"x.zip\"\r\nContent-Disposition: attachment; filename=\"x.zip\"\r\n\r\nzip\r\n\
--b--\r\n";
        let p = parse(raw, 1 << 20).unwrap();
        assert_eq!(p.sender, "Assura <factures@assura.ch>");
        assert_eq!(p.subject, "Facture");
        assert_eq!(p.message_id.as_deref(), Some("a1@assura.ch"));
        assert_eq!(p.attachments.len(), 1);
        assert_eq!(p.attachments[0].filename, "facture.pdf");
        assert_eq!(p.attachments[0].mime, "application/pdf");
        assert_eq!(&p.attachments[0].bytes[..], b"%PDF-1.4\n");
        assert!(parse(raw, 4).unwrap().attachments.is_empty());
    }

    #[test]
    fn invitations_beside_the_text() {
        let raw = |method: &str| {
            format!(
                "From: Ana <ana@example.org>\r\nSubject: Lunch\r\nMIME-Version: 1.0\r\n\
Content-Type: multipart/alternative; boundary=\"b\"\r\n\r\n\
--b\r\nContent-Type: text/plain\r\n\r\nLunch?\r\n\
--b\r\nContent-Type: text/calendar; charset=utf-8; method={method}\r\n\r\n\
BEGIN:VCALENDAR\r\nMETHOD:{method}\r\nEND:VCALENDAR\r\n--b--\r\n"
            )
        };
        let found = |method: &str| parse(raw(method).as_bytes(), 1 << 20).unwrap().invitation;
        assert!(found("REQUEST").unwrap().contains("BEGIN:VCALENDAR"));
        assert!(found("CANCEL").is_some());
        assert!(
            found("REPLY").is_none(),
            "someone's answer isn't an invitation"
        );
    }
}
