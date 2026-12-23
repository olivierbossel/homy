//! Signing in with Google or Microsoft: one authorization (code with PKCE) for all the services a
//! member picked. Settings → Connected accounts, Settings → Email and Calendar all start here; the
//! state remembers which one did, so the member goes back where they were.

use super::catalog::{self, AuthKind, Service};
use super::oauth::{self, Providers};
use super::{Access, Credentials, Grant, LinkOptions, MailAccess, MailOptions, Servers};
use crate::calendar::providers::{google, microsoft};
use crate::mailboxes::{self, imap};
use crate::{Error, Result, auth, auth::AuthContext, members, secret::ServerKey};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, types::Json};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Default, Deserialize, ToSchema)]
#[schema(as = ConnectionSignIn)]
pub struct StartSignIn {
    /// What to give Homy: `mail`, `calendar`.
    pub services: Vec<Service>,
    pub mail_agent_access: Option<MailAccess>,
    /// The app page to come back to, with `connection=<id>` or `connectionError=<message>`.
    /// Without it the browser lands on a page saying the account is connected.
    pub return_to: Option<String>,
    /// Sign one of my connections in again (or add services to it).
    pub connection_id: Option<Uuid>,
    /// Microsoft calendars: also allow Teams meetings.
    #[serde(default)]
    pub teams: bool,
    #[serde(default)]
    pub mail: MailOptions,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SignInUrl {
    /// The provider's sign-in page, to open in the browser.
    pub url: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Options {
    mail_agent_access: Option<MailAccess>,
    teams: bool,
    mail: MailOptions,
}

/// How long a sign-in may take.
const MINUTES: i64 = 15;

pub(crate) fn check_return_to(return_to: &str) -> Result<()> {
    let r = return_to.trim();
    if r.starts_with("https://")
        || r.starts_with("http://")
        || r.starts_with("homy://")
        || r.starts_with("tauri://")
    {
        Ok(())
    } else {
        Err(Error::validation("return_to must be an app address"))
    }
}

/// Start signing in: the page of the provider, asking for the services' scopes only.
#[allow(clippy::too_many_arguments)]
pub async fn start(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    provider: &str,
    origin: &str,
    redirect_uri: &str,
    input: StartSignIn,
) -> Result<SignInUrl> {
    let spec = catalog::get(provider).ok_or_else(|| Error::not_found("provider"))?;
    if spec.auth != AuthKind::Oauth {
        return Err(Error::validation(format!(
            "{} connects with a password",
            spec.name
        )));
    }
    let mut services = super::ordered(&input.services);
    if let Some(id) = input.connection_id {
        let c = super::get(db, ctx, id).await?;
        if c.provider != provider {
            return Err(Error::validation("this account is with another provider"));
        }
        // Signing in again asks for what the account has, plus what was added.
        let new: Vec<Service> = services
            .iter()
            .copied()
            .filter(|s| !c.services.contains(s))
            .collect();
        if !new.is_empty() {
            super::check_offer(db, ctx, provider, &new).await?;
        }
        services.extend(c.services);
        services = super::ordered(&services);
        super::may_connect(ctx)?;
    } else {
        super::check_offer(db, ctx, provider, &services).await?;
    }
    if services.is_empty() {
        return Err(Error::validation("choose at least one service"));
    }
    if !super::oauth_ready(db, p, provider).await? {
        return Err(Error::Conflict(format!(
            "sign-in with {} isn't set up on this installation",
            spec.name
        )));
    }
    if services.contains(&Service::Mail) {
        mailboxes::check_monitors(&input.mail.monitors, ctx.apps)?;
        mailboxes::check_lookback(input.mail.lookback_days)?;
    }
    if let Some(r) = &input.return_to {
        check_return_to(r)?;
    }
    let app = p.oauth_app(db, key, provider).await?;
    let (state, hash) = auth::generate_token("hcs_");
    let (verifier, _) = auth::generate_token("");
    let options = Options {
        mail_agent_access: input.mail_agent_access,
        teams: input.teams,
        mail: input.mail,
    };
    sqlx::query("DELETE FROM connection_oauth_states WHERE expires_at < now()")
        .execute(db)
        .await?;
    sqlx::query(
        "INSERT INTO connection_oauth_states (state_hash, household_id, user_id, provider, origin,
             services, verifier, redirect_uri, return_to, connection_id, options, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(hash)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(provider)
    .bind(origin)
    .bind(services.iter().map(|s| s.as_str()).collect::<Vec<_>>())
    .bind(&verifier)
    .bind(redirect_uri)
    .bind(input.return_to.as_deref().map(str::trim))
    .bind(input.connection_id)
    .bind(Json(&options))
    .bind(Utc::now() + Duration::minutes(MINUTES))
    .execute(db)
    .await?;
    let scope = catalog::authorize_scopes(provider, &services, options.teams);
    let challenge = oauth::challenge(&verifier);
    let mut q: Vec<(&str, &str)> = vec![
        ("client_id", &app.client_id),
        ("redirect_uri", redirect_uri),
        ("response_type", "code"),
        ("scope", &scope),
        ("state", &state),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
    ];
    let base = if provider == "google" {
        q.extend([
            ("access_type", "offline"),
            ("prompt", "consent"),
            ("include_granted_scopes", "true"),
        ]);
        p.endpoints.google_auth.clone()
    } else {
        q.extend([("response_mode", "query"), ("prompt", "select_account")]);
        app.tenanted(&p.endpoints.ms_auth)
    };
    Ok(SignInUrl {
        url: format!("{base}?{}", oauth::query(&q)),
    })
}

/// What a finished sign-in made.
#[derive(Debug)]
pub struct Done {
    pub connection_id: Uuid,
    pub account: String,
    pub mailbox_id: Option<Uuid>,
    pub calendar_account_id: Option<Uuid>,
    /// A service that couldn't be set up (the others were).
    pub warning: Option<String>,
}

#[derive(Debug)]
pub struct Finished {
    /// `connections`, `mail` or `calendar`.
    pub origin: String,
    pub return_to: Option<String>,
    pub outcome: Result<Done>,
}

impl Finished {
    /// `return_to` with the outcome in its query (`<prefix>=<id>` or `<prefix>Error=…`).
    pub fn back(&self, param: &str, id: Option<Uuid>) -> Option<String> {
        let to = self.return_to.as_deref()?;
        let sep = if to.contains('?') { '&' } else { '?' };
        Some(match &self.outcome {
            Ok(d) => {
                let mut s = format!("{to}{sep}{param}={}", id.unwrap_or(d.connection_id));
                if let Some(w) = &d.warning {
                    s.push_str(&format!("&connectionWarning={}", oauth::urlencoding(w)));
                }
                s
            }
            Err(e) => format!(
                "{to}{sep}{param}Error={}",
                oauth::urlencoding(&e.to_string())
            ),
        })
    }
}

#[derive(sqlx::FromRow)]
struct Pending {
    household_id: Uuid,
    user_id: Uuid,
    provider: String,
    origin: String,
    services: Vec<String>,
    verifier: String,
    redirect_uri: String,
    return_to: Option<String>,
    connection_id: Option<Uuid>,
    options: Json<Options>,
}

/// The provider sent the browser back. Unknown or used states answer 404; anything else is in
/// [`Finished::outcome`], for the page the member lands on.
pub async fn finish(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    state: &str,
    code: Option<&str>,
    error: Option<&str>,
) -> Result<Finished> {
    let pending: Pending = sqlx::query_as(
        "DELETE FROM connection_oauth_states
         WHERE state_hash = $1 AND expires_at > now() AND provider IN ('google', 'microsoft')
         RETURNING household_id, user_id, provider, origin, services, verifier, redirect_uri,
                   return_to, connection_id, options",
    )
    .bind(auth::hash_token(state))
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("sign-in"))?;
    let outcome = complete(db, p, key, &pending, code, error).await;
    Ok(Finished {
        origin: pending.origin,
        return_to: pending.return_to,
        outcome,
    })
}

async fn complete(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    pending: &Pending,
    code: Option<&str>,
    error: Option<&str>,
) -> Result<Done> {
    if let Some(e) = error {
        return Err(Error::validation(format!("sign-in cancelled ({e})")));
    }
    let code = code.ok_or_else(|| Error::validation("no sign-in code"))?;
    let ctx = members::context(db, pending.household_id, pending.user_id).await?;
    let provider = pending.provider.as_str();
    let mut services: Vec<Service> = super::ordered(
        &pending
            .services
            .iter()
            .filter_map(|s| Service::parse(s))
            .collect::<Vec<_>>(),
    );
    let options = &pending.options.0;
    let app = p.oauth_app(db, key, provider).await?;
    let token_url = p.token_url(provider, &app);
    let resources = catalog::resources(provider, &services);
    let first = *resources
        .first()
        .ok_or_else(|| Error::validation("nothing to sign in for"))?;
    let scope = (provider == "microsoft" && resources.len() > 1)
        .then(|| catalog::resource_scopes(first, &services, options.teams));
    let t = oauth::exchange_for(
        &p.http,
        &token_url,
        &app,
        code,
        &pending.redirect_uri,
        &pending.verifier,
        scope.as_deref(),
    )
    .await?;
    let email = match t.id_token.as_deref().and_then(oauth::id_token_email) {
        Some(e) => e,
        None if provider == "google" => {
            google::email(&p.http, &p.endpoints, &t.access_token).await?
        }
        None if first == catalog::Resource::Graph => {
            microsoft::email(&p.http, &p.endpoints, &t.access_token).await?
        }
        None => {
            return Err(Error::validation(
                "the provider didn't say which account this is",
            ));
        }
    };
    let existing = match pending.connection_id {
        Some(id) => {
            let c = super::get(db, &ctx, id).await?;
            if !c.account.eq_ignore_ascii_case(&email) {
                return Err(Error::validation(format!(
                    "you signed in as {email}, not {}",
                    c.account
                )));
            }
            Some(c)
        }
        None => None,
    };

    // Mail is tested before anything is saved; when it fails the other services still go on.
    let mut warning = None;
    let mut folder = None;
    let linked_mail = existing.as_ref().is_some_and(|c| c.mailbox_id.is_some());
    if services.contains(&Service::Mail) && !linked_mail {
        let (host, port, tls) = p
            .imap(provider)
            .ok_or_else(|| Error::validation("no mail server for this account"))?;
        let probe = mailboxes::probe(
            &host,
            port,
            tls,
            imap::Login::XOAuth2 {
                user: &email,
                token: &t.access_token,
            },
            "INBOX",
        )
        .await;
        match probe {
            Ok(f) => folder = Some(f),
            Err(e) if services.len() == 1 => return Err(e),
            Err(e) => {
                warning = Some(format!("mail couldn't be read: {e}"));
                services.retain(|s| *s != Service::Mail);
            }
        }
    }

    let grant = Grant {
        services: services.clone(),
        refresh_token: t.refresh_token,
        teams: options.teams,
        access: vec![Access {
            resource: first,
            token: t.access_token,
            expires_at: t.expires_at,
        }],
    };
    let old: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT credentials FROM connections
         WHERE household_id = $1 AND user_id = $2 AND provider = $3 AND lower(account) = lower($4)",
    )
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(provider)
    .bind(&email)
    .fetch_optional(db)
    .await?;
    let grants = match old.map(|s| Credentials::open(key, &s)) {
        Some(Ok(Credentials::Oauth { grants })) => super::merge_grants(grants, grant),
        _ => vec![grant],
    };
    let id = super::save(
        db,
        key,
        &ctx,
        provider,
        &email,
        &Servers {
            imap: p.imap(provider).map(|(host, port, tls)| super::MailServer {
                host,
                port: i32::from(port),
                tls,
            }),
            smtp: p.smtp(provider).map(|(host, port, tls)| super::MailServer {
                host,
                port: i32::from(port),
                tls,
            }),
            ..Default::default()
        },
        &Credentials::Oauth { grants },
        options.mail_agent_access,
    )
    .await?;
    let linked = super::link(
        db,
        key,
        &ctx,
        id,
        &services,
        &LinkOptions {
            mail: options.mail.clone(),
            folder,
        },
    )
    .await;
    if let Err(e) = linked {
        super::drop_if_empty(db, id).await?;
        return Err(e);
    }
    // A new sign-in clears what the old one left.
    sqlx::query(
        "UPDATE mailboxes SET last_error = NULL, paused = false, next_check_at = now()
         WHERE connection_id = $1",
    )
    .bind(id)
    .execute(db)
    .await?;
    sqlx::query(
        "UPDATE calendar_accounts SET status = 'ok', last_error = NULL, display = $2
         WHERE connection_id = $1",
    )
    .bind(id)
    .bind(&email)
    .execute(db)
    .await?;
    let c = super::get(db, &ctx, id).await?;
    Ok(Done {
        connection_id: id,
        account: c.account,
        mailbox_id: c.mailbox_id,
        calendar_account_id: c.calendar_account_id,
        warning,
    })
}
