//! Connected accounts: a member signs in once per account (Google, Microsoft, a provider with an
//! app password, Nextcloud, or any server) and picks what it gives Homy: mail, calendars, and
//! later contacts. The connection holds the credentials; each service hangs off it (a mailbox,
//! a calendar account) and keeps its own state. A connection belongs to its member only.

pub mod admin;
pub mod catalog;
pub(crate) mod mail;
pub mod mail_tools;
pub mod nextcloud;
pub mod oauth;
pub mod outbox;
pub mod sign_in;
pub mod tokens;

use crate::{
    Error, Result,
    apps::{AppId, AppSet},
    auth::AuthContext,
    calendar::providers as cal,
    mailboxes::{self, Monitor, imap},
    members::Profile,
    new_id,
    secret::ServerKey,
};
use catalog::{AuthKind, Resource, Service, Spec};
use chrono::{DateTime, Utc};
use oauth::Providers;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool, types::Json};
use utoipa::ToSchema;
use uuid::Uuid;

// ---------------------------------------------------------------- types

/// What the assistant may do with an account's mail; each level includes the ones before.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum MailAccess {
    #[default]
    None,
    Read,
    Draft,
    Send,
}

impl MailAccess {
    pub fn as_str(self) -> &'static str {
        match self {
            MailAccess::None => "none",
            MailAccess::Read => "read",
            MailAccess::Draft => "draft",
            MailAccess::Send => "send",
        }
    }

    pub fn parse(s: &str) -> MailAccess {
        match s {
            "read" => MailAccess::Read,
            "draft" => MailAccess::Draft,
            "send" => MailAccess::Send,
            _ => MailAccess::None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct MailServer {
    pub host: String,
    pub port: i32,
    #[serde(default = "yes")]
    pub tls: bool,
}

fn yes() -> bool {
    true
}

/// Where the account's services are. Google and Microsoft need none (Homy knows them).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Servers {
    pub imap: Option<MailServer>,
    pub smtp: Option<MailServer>,
    pub caldav: Option<String>,
    pub carddav: Option<String>,
}

impl Servers {
    /// A preset's servers, with what the member changed on top.
    fn preset(spec: &Spec, over: Option<Servers>) -> Servers {
        let mail = |s: Option<catalog::Server>| {
            s.map(|s| MailServer {
                host: s.host.into(),
                port: i32::from(s.port),
                tls: !s.local(),
            })
        };
        let base = Servers {
            imap: mail(spec.imap),
            smtp: mail(spec.smtp),
            caldav: spec.caldav.map(String::from),
            carddav: spec.carddav.map(String::from),
        };
        let Some(o) = over else { return base };
        Servers {
            imap: o.imap.filter(|s| !s.host.trim().is_empty()).or(base.imap),
            smtp: o.smtp.filter(|s| !s.host.trim().is_empty()).or(base.smtp),
            caldav: o.caldav.filter(|s| !s.trim().is_empty()).or(base.caldav),
            carddav: o.carddav.filter(|s| !s.trim().is_empty()).or(base.carddav),
        }
    }
}

/// The sealed part of a connection.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Credentials {
    Password { username: String, password: String },
    Oauth { grants: Vec<Grant> },
}

/// One sign-in: the services it was asked for, and its tokens.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Grant {
    pub services: Vec<Service>,
    pub refresh_token: Option<String>,
    /// Microsoft: Teams meetings were asked for too.
    #[serde(default)]
    pub teams: bool,
    #[serde(default)]
    pub access: Vec<Access>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Access {
    pub resource: Resource,
    pub token: String,
    /// Unix seconds.
    pub expires_at: i64,
}

impl Credentials {
    pub(crate) fn seal(&self, key: &ServerKey) -> Vec<u8> {
        key.seal(&serde_json::to_vec(self).expect("credentials serialize"))
    }

    pub(crate) fn open(key: &ServerKey, sealed: &[u8]) -> Result<Credentials> {
        serde_json::from_slice(&key.open(sealed)?)
            .map_err(|_| Error::validation("this account's details can't be read"))
    }

    /// The services some grant covers (all of them for a password).
    fn covers(&self, s: Service) -> bool {
        match self {
            Credentials::Password { .. } => true,
            Credentials::Oauth { grants } => grants.iter().any(|g| g.services.contains(&s)),
        }
    }
}

/// A newer sign-in replaces the grants it covers; older ones keep what it didn't ask for.
pub(crate) fn merge_grants(old: Vec<Grant>, new: Grant) -> Vec<Grant> {
    let mut out = vec![];
    for mut g in old {
        g.services.retain(|s| !new.services.contains(s));
        if !g.services.is_empty() {
            out.push(g);
        }
    }
    out.insert(0, new);
    out
}

/// Services in a stable order (mail first: it decides which Microsoft token a sign-in returns).
pub(crate) fn ordered(services: &[Service]) -> Vec<Service> {
    Service::ALL
        .into_iter()
        .filter(|s| services.contains(s))
        .collect()
}

/// A connected account, as its member sees it.
#[derive(Debug, Serialize, ToSchema)]
pub struct Connection {
    pub id: Uuid,
    pub provider: String,
    /// The provider's name.
    pub name: String,
    pub auth: AuthKind,
    /// The login: an email address or a user name.
    pub account: String,
    pub servers: Servers,
    pub services: Vec<Service>,
    pub mail_agent_access: MailAccess,
    /// `ok`, `error`, or `reauth` (sign in again), including its services' state.
    pub status: String,
    pub last_error: Option<String>,
    /// The email address that reads this account's mail.
    pub mailbox_id: Option<Uuid>,
    /// The calendar account that syncs its calendars.
    pub calendar_account_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(FromRow)]
struct Row {
    id: Uuid,
    provider: String,
    account: String,
    servers: Json<Servers>,
    services: Vec<String>,
    mail_agent_access: String,
    status: String,
    last_error: Option<String>,
    mailbox_id: Option<Uuid>,
    calendar_account_id: Option<Uuid>,
    created_at: DateTime<Utc>,
}

impl From<Row> for Connection {
    fn from(r: Row) -> Self {
        let spec = catalog::get(&r.provider);
        Connection {
            id: r.id,
            name: spec.map(|s| s.name).unwrap_or("Other server").into(),
            auth: spec.map(|s| s.auth).unwrap_or(AuthKind::Manual),
            provider: r.provider,
            account: r.account,
            servers: r.servers.0,
            services: ordered(
                &r.services
                    .iter()
                    .filter_map(|s| Service::parse(s))
                    .collect::<Vec<_>>(),
            ),
            mail_agent_access: MailAccess::parse(&r.mail_agent_access),
            status: r.status,
            last_error: r.last_error,
            mailbox_id: r.mailbox_id,
            calendar_account_id: r.calendar_account_id,
            created_at: r.created_at,
        }
    }
}

/// The connection with its services' problems folded in: a mailbox error, a calendar account
/// that needs signing in again.
const SELECT: &str = "SELECT c.id, c.provider, c.account, c.servers, c.services,
        c.mail_agent_access,
        CASE WHEN c.status = 'reauth' OR a.status = 'reauth' THEN 'reauth'
             WHEN c.status = 'error' OR a.status = 'error' OR m.last_error IS NOT NULL
                 THEN 'error'
             ELSE 'ok' END AS status,
        coalesce(c.last_error, a.last_error, m.last_error) AS last_error,
        m.id AS mailbox_id, a.id AS calendar_account_id, c.created_at
    FROM connections c
    LEFT JOIN mailboxes m ON m.connection_id = c.id
    LEFT JOIN calendar_accounts a ON a.connection_id = c.id";

pub(crate) fn may_connect(ctx: &AuthContext) -> Result<()> {
    if ctx.policy.profile == Profile::Guest {
        return Err(Error::Forbidden("guests can't connect accounts".into()));
    }
    Ok(())
}

/// My connected accounts.
pub async fn list(db: &PgPool, ctx: &AuthContext) -> Result<Vec<Connection>> {
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "{SELECT} WHERE c.household_id = $1 AND c.user_id = $2 ORDER BY c.created_at"
    ))
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(Connection::from).collect())
}

/// One of my connections; anyone else's answers 404.
pub async fn get(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<Connection> {
    let row: Option<Row> = sqlx::query_as(&format!(
        "{SELECT} WHERE c.id = $1 AND c.household_id = $2 AND c.user_id = $3"
    ))
    .bind(id)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .fetch_optional(db)
    .await?;
    row.map(Connection::from)
        .ok_or_else(|| Error::not_found("connected account"))
}

// ---------------------------------------------------------------- what members can use

/// A provider a member can connect, and what for.
#[derive(Debug, Serialize, ToSchema)]
pub struct OfferedProvider {
    pub id: String,
    pub name: String,
    pub auth: AuthKind,
    /// The services this member can turn on with it.
    pub services: Vec<Service>,
    /// The servers it fills in.
    pub servers: Servers,
    /// Where the provider explains app passwords.
    pub help_url: Option<String>,
}

/// The admin's choice for one provider: `None` means on, every service.
pub(crate) async fn allowed(db: &PgPool, provider: &str) -> Result<Option<Vec<Service>>> {
    let row: Option<(bool, Vec<String>)> =
        sqlx::query_as("SELECT enabled, services FROM connection_providers WHERE provider = $1")
            .bind(provider)
            .fetch_optional(db)
            .await?;
    Ok(match row {
        None => None,
        Some((false, _)) => Some(vec![]),
        Some((true, s)) => Some(s.iter().filter_map(|s| Service::parse(s)).collect()),
    })
}

/// The services a member may turn on for a provider: in the catalog, allowed by the admin,
/// ready in Homy, and with their app on.
pub(crate) async fn services_for(db: &PgPool, spec: &Spec, apps: AppSet) -> Result<Vec<Service>> {
    let admin = allowed(db, spec.id).await?;
    Ok(spec
        .services
        .iter()
        .copied()
        .filter(|s| s.ready())
        .filter(|s| admin.as_ref().is_none_or(|a| a.contains(s)))
        .filter(|s| match s {
            Service::Calendar => apps.contains(AppId::Calendar),
            Service::Contacts => apps.contains(AppId::Contacts),
            Service::Mail => true,
        })
        .collect())
}

/// Google and Microsoft are offered once the installation has their OAuth client.
pub async fn oauth_ready(db: &PgPool, p: &Providers, provider: &str) -> Result<bool> {
    let env = match provider {
        "google" => p.google.is_some(),
        "microsoft" => p.microsoft.is_some(),
        _ => return Ok(false),
    };
    if env {
        return Ok(true);
    }
    Ok(
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM oauth_providers WHERE provider = $1)")
            .bind(provider)
            .fetch_one(db)
            .await?,
    )
}

/// The providers I can connect.
pub async fn offered(
    db: &PgPool,
    p: &Providers,
    ctx: &AuthContext,
) -> Result<Vec<OfferedProvider>> {
    if ctx.policy.profile == Profile::Guest {
        return Ok(vec![]);
    }
    let mut out = vec![];
    for spec in catalog::CATALOG {
        if spec.auth == AuthKind::Oauth && !oauth_ready(db, p, spec.id).await? {
            continue;
        }
        let services = services_for(db, spec, ctx.apps).await?;
        if services.is_empty() {
            continue;
        }
        out.push(OfferedProvider {
            id: spec.id.into(),
            name: spec.name.into(),
            auth: spec.auth,
            services,
            servers: Servers::preset(spec, None),
            help_url: spec.help_url.map(String::from),
        });
    }
    Ok(out)
}

/// The provider, refused when it is off or a service isn't offered (409).
pub(crate) async fn check_offer(
    db: &PgPool,
    ctx: &AuthContext,
    provider: &str,
    services: &[Service],
) -> Result<&'static Spec> {
    may_connect(ctx)?;
    let spec = catalog::get(provider).ok_or_else(|| Error::not_found("provider"))?;
    if services.is_empty() {
        return Err(Error::validation("choose at least one service"));
    }
    let can = services_for(db, spec, ctx.apps).await?;
    if can.is_empty() {
        return Err(Error::Conflict(format!(
            "{} isn't offered on this installation",
            spec.name
        )));
    }
    if let Some(s) = services.iter().find(|s| !can.contains(s)) {
        return Err(Error::Conflict(format!(
            "{} can't be used for {} here",
            spec.name,
            s.as_str()
        )));
    }
    Ok(spec)
}

// ---------------------------------------------------------------- connecting with a password

/// Mail choices made when connecting.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct MailOptions {
    /// The address to read (defaults to the account).
    pub address: Option<String>,
    #[serde(default)]
    pub lookback_days: i32,
    #[serde(default)]
    pub monitors: Vec<Monitor>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewConnection {
    /// A catalog id that signs in with a password: a preset, or `other`.
    pub provider: String,
    /// The login: usually the email address.
    pub account: String,
    pub password: String,
    pub services: Vec<Service>,
    #[serde(default)]
    pub mail_agent_access: MailAccess,
    /// Servers to use instead of the preset's (required for `other`).
    pub servers: Option<Servers>,
    #[serde(default)]
    pub mail: MailOptions,
}

/// Each service is tested with these details before anything is saved.
async fn check_services(
    db: &PgPool,
    p: &Providers,
    servers: &Servers,
    username: &str,
    password: &str,
    services: &[Service],
) -> Result<Option<imap::Folder>> {
    let mut folder = None;
    for s in services {
        match s {
            Service::Mail => {
                let imap_server = servers
                    .imap
                    .as_ref()
                    .ok_or_else(|| Error::validation("enter the IMAP server"))?;
                let (host, port, tls) = mailboxes::clean_server(imap_server)?;
                mailboxes::check_host(db, &host, port, tls).await?;
                folder = Some(
                    mailboxes::probe(
                        &host,
                        port,
                        tls,
                        imap::Login::Password {
                            user: username,
                            password,
                        },
                        "INBOX",
                    )
                    .await?,
                );
            }
            Service::Calendar => {
                let url = servers
                    .caldav
                    .as_deref()
                    .ok_or_else(|| Error::validation("enter the CalDAV address"))?;
                cal::check_caldav(db, p, url, username, password).await?;
            }
            Service::Contacts => {
                let url = servers
                    .carddav
                    .as_deref()
                    .ok_or_else(|| Error::validation("enter the CardDAV address"))?;
                crate::contacts::remote::check_carddav(db, p, url, username, password).await?;
            }
        }
    }
    Ok(folder)
}

/// Connect an account with a password (a preset or any server): each service is tested, then
/// the connection and its services are saved. Connecting the same login again renews it.
pub async fn connect(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    input: NewConnection,
) -> Result<Connection> {
    let services = ordered(&input.services);
    let spec = check_offer(db, ctx, &input.provider, &services).await?;
    if !matches!(spec.auth, AuthKind::AppPassword | AuthKind::Manual) {
        return Err(Error::validation(format!(
            "{} connects by signing in",
            spec.name
        )));
    }
    let account = input.account.trim().to_string();
    if account.is_empty() || account.len() > 254 {
        return Err(Error::validation("enter the login"));
    }
    if input.password.is_empty() {
        return Err(Error::validation("enter the password"));
    }
    let servers = Servers::preset(spec, input.servers);
    if services.contains(&Service::Mail) {
        mailboxes::check_monitors(&input.mail.monitors, ctx.apps)?;
        mailboxes::check_lookback(input.mail.lookback_days)?;
    }
    let folder = check_services(db, p, &servers, &account, &input.password, &services).await?;
    let creds = Credentials::Password {
        username: account.clone(),
        password: input.password,
    };
    let id = save(
        db,
        key,
        ctx,
        spec.id,
        &account,
        &servers,
        &creds,
        Some(input.mail_agent_access),
    )
    .await?;
    let linked = link(
        db,
        key,
        ctx,
        id,
        &services,
        &LinkOptions {
            mail: input.mail,
            folder,
        },
    )
    .await;
    if let Err(e) = linked {
        drop_if_empty(db, id).await?;
        return Err(e);
    }
    get(db, ctx, id).await
}

/// Insert or renew a connection (same member, provider and login).
#[allow(clippy::too_many_arguments)]
pub(crate) async fn save(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    provider: &str,
    account: &str,
    servers: &Servers,
    creds: &Credentials,
    access: Option<MailAccess>,
) -> Result<Uuid> {
    Ok(sqlx::query_scalar(
        "INSERT INTO connections (id, household_id, user_id, provider, account, servers,
             credentials, mail_agent_access)
         VALUES ($1, $2, $3, $4, $5, $6, $7, coalesce($8, 'none'))
         ON CONFLICT (household_id, user_id, provider, lower(account)) DO UPDATE
         SET servers = $6, credentials = $7,
             mail_agent_access = coalesce($8, connections.mail_agent_access),
             status = 'ok', last_error = NULL
         RETURNING id",
    )
    .bind(new_id())
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(provider)
    .bind(account)
    .bind(Json(servers))
    .bind(creds.seal(key))
    .bind(access.map(MailAccess::as_str))
    .fetch_one(db)
    .await?)
}

// ---------------------------------------------------------------- services

#[derive(Default)]
pub(crate) struct LinkOptions {
    pub mail: MailOptions,
    /// The mail folder as the connection test found it.
    pub folder: Option<imap::Folder>,
}

/// What a connection gives a mailbox or a calendar account.
pub(crate) struct Loaded {
    pub provider: String,
    pub account: String,
    pub servers: Servers,
    pub creds: Credentials,
}

pub(crate) async fn load(db: &PgPool, key: &ServerKey, id: Uuid) -> Result<Loaded> {
    let (provider, account, servers, sealed): (String, String, Json<Servers>, Vec<u8>) =
        sqlx::query_as(
            "SELECT provider, account, servers, credentials FROM connections WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("connected account"))?;
    Ok(Loaded {
        provider,
        account,
        servers: servers.0,
        creds: Credentials::open(key, &sealed)?,
    })
}

/// Make the rows of these services (a mailbox, a calendar account) and add them to the
/// connection. Rows that exist are kept.
pub(crate) async fn link(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    id: Uuid,
    services: &[Service],
    opts: &LinkOptions,
) -> Result<()> {
    let c = load(db, key, id).await?;
    let oauth = matches!(c.creds, Credentials::Oauth { .. });
    for s in services {
        match s {
            Service::Mail => {
                let (host, port, tls) = match (&c.servers.imap, oauth) {
                    (Some(m), _) => mailboxes::clean_server(m)?,
                    (None, true) => {
                        let spec = catalog::get(&c.provider)
                            .and_then(|s| s.imap)
                            .ok_or_else(|| Error::validation("no mail server for this account"))?;
                        (spec.host.to_string(), spec.port, true)
                    }
                    (None, false) => return Err(Error::validation("enter the IMAP server")),
                };
                let address = opts
                    .mail
                    .address
                    .as_deref()
                    .map(str::trim)
                    .filter(|a| !a.is_empty())
                    .unwrap_or(&c.account)
                    .to_lowercase();
                let username = match &c.creds {
                    Credentials::Password { username, .. } => username.clone(),
                    Credentials::Oauth { .. } => c.account.clone(),
                };
                mailboxes::link(
                    db,
                    mailboxes::LinkMailbox {
                        connection_id: id,
                        household_id: ctx.household_id,
                        user_id: ctx.user_id,
                        provider: if oauth { &c.provider } else { "imap" },
                        address: &address,
                        host: &host,
                        port,
                        tls,
                        username: &username,
                        lookback_days: opts.mail.lookback_days,
                        monitors: &opts.mail.monitors,
                        folder: opts.folder,
                    },
                )
                .await?;
            }
            Service::Calendar => {
                ctx.apps.require(AppId::Calendar)?;
                let (provider, display) = if oauth {
                    (c.provider.clone(), c.account.clone())
                } else {
                    let host = c
                        .servers
                        .caldav
                        .as_deref()
                        .and_then(|u| reqwest::Url::parse(u).ok())
                        .and_then(|u| u.host_str().map(str::to_string))
                        .unwrap_or_default();
                    ("caldav".to_string(), format!("{} · {host}", c.account))
                };
                cal::link_account(db, ctx, id, &provider, &display).await?;
            }
            // Books are added from the account's list, one by one.
            Service::Contacts => ctx.apps.require(AppId::Contacts)?,
        }
        sqlx::query(
            "UPDATE connections SET services = array_append(services, $2)
             WHERE id = $1 AND NOT ($2 = ANY(services))",
        )
        .bind(id)
        .bind(s.as_str())
        .execute(db)
        .await?;
    }
    Ok(())
}

/// Turn a service off: its row goes (and what it brought), then the connection if it was the
/// last one.
pub(crate) async fn unlink(db: &PgPool, id: Uuid, service: Service) -> Result<()> {
    match service {
        Service::Mail => {
            sqlx::query("DELETE FROM mailboxes WHERE connection_id = $1")
                .bind(id)
                .execute(db)
                .await?;
        }
        Service::Calendar => cal::unlink_account(db, id).await?,
        Service::Contacts => crate::contacts::remote::unlink(db, id).await?,
    }
    sqlx::query("UPDATE connections SET services = array_remove(services, $2) WHERE id = $1")
        .bind(id)
        .bind(service.as_str())
        .execute(db)
        .await?;
    drop_if_empty(db, id).await
}

pub(crate) async fn drop_if_empty(db: &PgPool, id: Uuid) -> Result<()> {
    sqlx::query("DELETE FROM connections WHERE id = $1 AND cardinality(services) = 0")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateConnection {
    /// The services wanted: new ones are tested and added, missing ones turned off.
    pub services: Option<Vec<Service>>,
    pub mail_agent_access: Option<MailAccess>,
    /// A new password (password accounts); every service is tested with it first.
    pub password: Option<String>,
    /// Servers to change (password accounts).
    pub servers: Option<Servers>,
    /// Options for mail when it is turned on.
    #[serde(default)]
    pub mail: MailOptions,
}

/// Change a connection's services, assistant access, password or servers.
pub async fn update(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    id: Uuid,
    input: UpdateConnection,
) -> Result<Connection> {
    let current = get(db, ctx, id).await?;
    let mut c = load(db, key, id).await?;
    let wanted = input
        .services
        .as_deref()
        .map(ordered)
        .unwrap_or_else(|| current.services.clone());
    if wanted.is_empty() {
        return Err(Error::validation(
            "keep at least one service, or disconnect the account",
        ));
    }
    let added: Vec<Service> = wanted
        .iter()
        .copied()
        .filter(|s| !current.services.contains(s))
        .collect();
    if !added.is_empty() {
        check_offer(db, ctx, &current.provider, &added).await?;
    }
    if let Some(s) = added.iter().find(|s| !c.creds.covers(**s)) {
        return Err(Error::Conflict(format!(
            "sign in again to give Homy access to {}",
            s.as_str()
        )));
    }
    let mut folder = None;
    if let Credentials::Password { username, password } = &mut c.creds {
        let spec = catalog::get(&current.provider).ok_or_else(|| Error::not_found("provider"))?;
        let changed =
            input.password.as_deref().is_some_and(|p| !p.is_empty()) || input.servers.is_some();
        if let Some(pw) = input.password.as_deref().filter(|p| !p.is_empty()) {
            *password = pw.to_string();
        }
        if let Some(s) = input.servers.clone() {
            c.servers = Servers::preset(
                spec,
                Some(Servers {
                    imap: s.imap.or(c.servers.imap.clone()),
                    smtp: s.smtp.or(c.servers.smtp.clone()),
                    caldav: s.caldav.or(c.servers.caldav.clone()),
                    carddav: s.carddav.or(c.servers.carddav.clone()),
                }),
            );
        }
        // New details are tested on every service they serve; a new service on its own.
        let test: Vec<Service> = if changed {
            wanted.clone()
        } else {
            added.clone()
        };
        if !test.is_empty() {
            folder = check_services(db, p, &c.servers, username, password, &test).await?;
        }
        if changed {
            sqlx::query(
                "UPDATE connections SET credentials = $2, servers = $3, status = 'ok',
                     last_error = NULL WHERE id = $1",
            )
            .bind(id)
            .bind(c.creds.seal(key))
            .bind(Json(&c.servers))
            .execute(db)
            .await?;
            sqlx::query(
                "UPDATE mailboxes SET last_error = NULL, next_check_at = now()
                 WHERE connection_id = $1",
            )
            .bind(id)
            .execute(db)
            .await?;
            sqlx::query(
                "UPDATE calendar_accounts SET status = 'ok', last_error = NULL
                 WHERE connection_id = $1",
            )
            .bind(id)
            .execute(db)
            .await?;
        }
    } else if input.password.is_some() || input.servers.is_some() {
        return Err(Error::validation("sign in again to renew this account"));
    }
    if added.contains(&Service::Mail) {
        mailboxes::check_monitors(&input.mail.monitors, ctx.apps)?;
        mailboxes::check_lookback(input.mail.lookback_days)?;
        if folder.is_none() {
            folder = Some(oauth_folder(db, p, key, id, &c).await?);
        }
    }
    if let Some(a) = input.mail_agent_access {
        sqlx::query("UPDATE connections SET mail_agent_access = $2 WHERE id = $1")
            .bind(id)
            .bind(a.as_str())
            .execute(db)
            .await?;
    }
    link(
        db,
        key,
        ctx,
        id,
        &added,
        &LinkOptions {
            mail: input.mail,
            folder,
        },
    )
    .await?;
    for s in current.services.iter().filter(|s| !wanted.contains(s)) {
        unlink(db, id, *s).await?;
    }
    get(db, ctx, id).await
}

/// Log in to an OAuth account's mail to find its inbox.
async fn oauth_folder(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    id: Uuid,
    c: &Loaded,
) -> Result<imap::Folder> {
    let (host, port, tls) = match &c.servers.imap {
        Some(m) => mailboxes::clean_server(m)?,
        None => p
            .imap(&c.provider)
            .ok_or_else(|| Error::validation("no mail server for this account"))?,
    };
    let token = tokens::access_token(db, p, key, id, Service::Mail)
        .await
        .map_err(Error::from)?;
    mailboxes::probe(
        &host,
        port,
        tls,
        imap::Login::XOAuth2 {
            user: &c.account,
            token: &token,
        },
        "INBOX",
    )
    .await
}

/// Disconnect: every service leaves Homy; nothing changes on the provider.
pub async fn delete(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    let c = get(db, ctx, id).await?;
    if c.services.contains(&Service::Calendar) {
        cal::unlink_account(db, id).await?;
    }
    crate::contacts::remote::unlink(db, id).await?;
    sqlx::query("DELETE FROM connections WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// "Check now": read the mail and sync the calendars.
pub async fn check_now(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    id: Uuid,
) -> Result<Connection> {
    let c = get(db, ctx, id).await?;
    if let Some(m) = c.mailbox_id {
        mailboxes::queue(db, ctx.household_id, m).await?;
    }
    if let Some(a) = c.calendar_account_id
        && ctx.apps.contains(AppId::Calendar)
    {
        cal::sync_account(db, p, key, ctx, a).await?;
    }
    if c.services.contains(&Service::Contacts) {
        crate::contacts::remote::sync_connection(db, p, key, ctx, id).await?;
    }
    get(db, ctx, id).await
}

/// Mark a connection and its services as needing a new sign-in.
pub(crate) async fn needs_sign_in(db: &PgPool, id: Uuid, why: &str) -> Result<()> {
    sqlx::query("UPDATE connections SET status = 'reauth', last_error = $2 WHERE id = $1")
        .bind(id)
        .bind(why)
        .execute(db)
        .await?;
    sqlx::query("UPDATE calendar_accounts SET status = 'reauth' WHERE connection_id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------- adopting older rows

/// Turn email addresses and calendar accounts made before connections into connections, merging
/// one member's rows with the same provider and login. Runs at startup; does nothing twice.
pub async fn adopt(db: &PgPool, key: &ServerKey) -> Result<usize> {
    let mut n = 0;
    #[allow(clippy::type_complexity)]
    let mails: Vec<(
        Uuid,
        Uuid,
        Uuid,
        String,
        String,
        String,
        i32,
        bool,
        String,
        Option<Vec<u8>>,
    )> = sqlx::query_as(
        "SELECT id, household_id, user_id, provider, address, host, port, tls, username, secret
             FROM mailboxes WHERE connection_id IS NULL AND secret IS NOT NULL",
    )
    .fetch_all(db)
    .await?;
    for (id, hh, user, provider, address, host, port, tls, username, secret) in mails {
        let Some(secret) = secret else { continue };
        let Ok(secret) = key
            .open(&secret)
            .map(|s| String::from_utf8_lossy(&s).into_owned())
        else {
            continue;
        };
        let (kind, account, servers, creds) = if provider == "imap" {
            (
                "other",
                username.clone(),
                Servers {
                    imap: Some(MailServer { host, port, tls }),
                    ..Default::default()
                },
                Credentials::Password {
                    username,
                    password: secret,
                },
            )
        } else {
            (
                provider.as_str(),
                address.clone(),
                Servers::default(),
                Credentials::Oauth {
                    grants: vec![Grant {
                        services: vec![Service::Mail],
                        refresh_token: Some(secret),
                        teams: false,
                        access: vec![],
                    }],
                },
            )
        };
        let conn = adopt_one(
            db,
            key,
            hh,
            user,
            kind,
            &account,
            servers,
            creds,
            Service::Mail,
        )
        .await?;
        sqlx::query("UPDATE mailboxes SET connection_id = $2, secret = NULL WHERE id = $1")
            .bind(id)
            .bind(conn)
            .execute(db)
            .await?;
        n += 1;
    }
    #[allow(clippy::type_complexity)]
    let cals: Vec<(Uuid, Uuid, Uuid, String, String, Option<Vec<u8>>)> = sqlx::query_as(
        "SELECT id, household_id, user_id, provider, display, credentials FROM calendar_accounts
         WHERE connection_id IS NULL AND provider IN ('caldav', 'google', 'microsoft')
           AND credentials IS NOT NULL",
    )
    .fetch_all(db)
    .await?;
    for (id, hh, user, provider, display, sealed) in cals {
        let Some(sealed) = sealed else { continue };
        let Some(old) = cal::legacy_credentials(key, &sealed) else {
            continue;
        };
        let (kind, account, servers, creds) = match old {
            cal::Legacy::Password {
                url,
                username,
                password,
            } => (
                "other",
                username.clone(),
                Servers {
                    caldav: Some(url),
                    ..Default::default()
                },
                Credentials::Password { username, password },
            ),
            cal::Legacy::OAuth {
                access_token,
                refresh_token,
                expires_at,
            } => (
                provider.as_str(),
                display.clone(),
                Servers::default(),
                Credentials::Oauth {
                    grants: vec![Grant {
                        services: vec![Service::Calendar],
                        refresh_token,
                        teams: false,
                        access: vec![Access {
                            resource: Resource::of(&provider, Service::Calendar)
                                .unwrap_or(Resource::Google),
                            token: access_token,
                            expires_at,
                        }],
                    }],
                },
            ),
        };
        let conn = adopt_one(
            db,
            key,
            hh,
            user,
            kind,
            &account,
            servers,
            creds,
            Service::Calendar,
        )
        .await?;
        sqlx::query(
            "UPDATE calendar_accounts SET connection_id = $2, credentials = NULL WHERE id = $1",
        )
        .bind(id)
        .bind(conn)
        .execute(db)
        .await?;
        n += 1;
    }
    if n > 0 {
        tracing::info!("{n} email addresses and calendar accounts became connected accounts");
    }
    Ok(n)
}

/// One older row's connection: a new one, or the member's matching one with this service
/// added. A password account only merges when the password is the same.
#[allow(clippy::too_many_arguments)]
async fn adopt_one(
    db: &PgPool,
    key: &ServerKey,
    household_id: Uuid,
    user_id: Uuid,
    provider: &str,
    account: &str,
    servers: Servers,
    creds: Credentials,
    service: Service,
) -> Result<Uuid> {
    let mut account = account.to_string();
    let existing: Option<(Uuid, Json<Servers>, Vec<u8>)> = sqlx::query_as(
        "SELECT id, servers, credentials FROM connections
         WHERE household_id = $1 AND user_id = $2 AND provider = $3 AND lower(account) = lower($4)",
    )
    .bind(household_id)
    .bind(user_id)
    .bind(provider)
    .bind(&account)
    .fetch_optional(db)
    .await?;
    if let Some((id, old_servers, sealed)) = existing {
        let old = Credentials::open(key, &sealed)?;
        let merged = match (old, &creds) {
            (Credentials::Oauth { grants }, Credentials::Oauth { grants: new }) => {
                Some(Credentials::Oauth {
                    grants: merge_grants(grants, new[0].clone()),
                })
            }
            (
                Credentials::Password { password: a, .. },
                Credentials::Password { password: b, .. },
            ) if a == *b => Some(creds.clone()),
            _ => None,
        };
        if let Some(merged) = merged {
            let s = old_servers.0;
            let servers = Servers {
                imap: s.imap.or(servers.imap),
                smtp: s.smtp.or(servers.smtp),
                caldav: s.caldav.or(servers.caldav),
                carddav: s.carddav.or(servers.carddav),
            };
            sqlx::query(
                "UPDATE connections SET credentials = $2, servers = $3,
                     services = array_append(array_remove(services, $4), $4) WHERE id = $1",
            )
            .bind(id)
            .bind(merged.seal(key))
            .bind(Json(&servers))
            .bind(service.as_str())
            .execute(db)
            .await?;
            return Ok(id);
        }
        // Same login, other password: kept apart, told apart by the service.
        account = format!("{account} ({})", service.as_str());
    }
    Ok(sqlx::query_scalar(
        "INSERT INTO connections (id, household_id, user_id, provider, account, servers,
             credentials, services)
         VALUES ($1, $2, $3, $4, $5, $6, $7, ARRAY[$8])
         ON CONFLICT (household_id, user_id, provider, lower(account)) DO UPDATE
         SET services = array_append(array_remove(connections.services, $8), $8)
         RETURNING id",
    )
    .bind(new_id())
    .bind(household_id)
    .bind(user_id)
    .bind(provider)
    .bind(&account)
    .bind(Json(&servers))
    .bind(creds.seal(key))
    .bind(service.as_str())
    .fetch_one(db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grant(services: &[Service], token: &str) -> Grant {
        Grant {
            services: services.to_vec(),
            refresh_token: Some(token.into()),
            teams: false,
            access: vec![],
        }
    }

    #[test]
    fn a_new_sign_in_replaces_what_it_covers() {
        let old = vec![
            grant(&[Service::Mail], "a"),
            grant(&[Service::Calendar], "b"),
        ];
        let merged = merge_grants(old, grant(&[Service::Mail, Service::Contacts], "c"));
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].refresh_token.as_deref(), Some("c"));
        assert_eq!(merged[1].services, [Service::Calendar]);
    }

    #[test]
    fn presets_fill_servers() {
        let s = Servers::preset(catalog::get("fastmail").unwrap(), None);
        assert_eq!(s.imap.as_ref().unwrap().host, "imap.fastmail.com");
        let s = Servers::preset(
            catalog::get("zoho").unwrap(),
            Some(Servers {
                imap: Some(MailServer {
                    host: "imap.zoho.eu".into(),
                    port: 993,
                    tls: true,
                }),
                ..Default::default()
            }),
        );
        assert_eq!(s.imap.unwrap().host, "imap.zoho.eu");
        assert_eq!(s.smtp.unwrap().host, "smtp.zoho.com");
        assert_eq!(
            ordered(&[Service::Calendar, Service::Mail]),
            [Service::Mail, Service::Calendar]
        );
    }
}
