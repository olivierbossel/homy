//! Homy as an OAuth 2.1 authorization server for its own MCP endpoint: an agent registers itself,
//! the member allows it in the app, and it gets tokens that work on `/mcp` and nowhere else.
//! Clients are public (no secret): PKCE and one-time refresh tokens protect them.

use crate::auth::{self, AuthContext, AuthVia, generate_token, hash_token};
use crate::connections::oauth::{challenge, query};
use crate::error::{Error, Result};
use crate::households::Role;
use crate::new_id;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

pub const ACCESS_PREFIX: &str = "hoa_";
const REFRESH_PREFIX: &str = "hor_";
const CODE_PREFIX: &str = "hoc_";
const CLIENT_PREFIX: &str = "hcl_";

pub const ACCESS_SECS: i64 = 3600;
const REFRESH_DAYS: i64 = 90;
const CODE_MINUTES: i64 = 5;
/// A refresh token used twice within this time: the first answer was lost, not the token.
const REUSE_SECS: i64 = 60;
/// Registered agents nobody allowed yet, at most: anyone can register.
const MAX_IDLE_CLIENTS: i64 = 500;

/// An error as OAuth clients expect it.
#[derive(Debug)]
pub struct OAuthError {
    pub code: &'static str,
    pub description: String,
}

impl OAuthError {
    pub fn new(code: &'static str, description: impl Into<String>) -> Self {
        Self {
            code,
            description: description.into(),
        }
    }
}

impl From<sqlx::Error> for OAuthError {
    fn from(e: sqlx::Error) -> Self {
        tracing::error!(error = %e, "agent sign-in failed");
        Self::new("server_error", "something went wrong")
    }
}

type OAuthResult<T> = std::result::Result<T, OAuthError>;

// ---------------------------------------------------------------- registration

#[derive(Debug, Deserialize)]
pub struct Registration {
    pub client_name: Option<String>,
    #[serde(default)]
    pub redirect_uris: Vec<String>,
}

fn loopback(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

/// An address split into what comes before its port, and the rest after it.
struct Address<'a> {
    https: bool,
    host: &'a str,
    rest: &'a str,
}

fn address(uri: &str) -> Option<Address<'_>> {
    let (https, after) = match uri.strip_prefix("https://") {
        Some(r) => (true, r),
        None => (false, uri.strip_prefix("http://")?),
    };
    let end = after.find(['/', '?']).unwrap_or(after.len());
    let (authority, rest) = after.split_at(end);
    let host = match authority.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => h,
        Some(_) if !authority.ends_with(']') => return None,
        _ => authority,
    };
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-');
    (!host.is_empty() && (loopback(host) || host.bytes().all(plain))).then_some(Address {
        https,
        host,
        rest,
    })
}

/// Whether codes may be sent there: over HTTPS, or to a program on the member's own computer.
fn valid_redirect(uri: &str) -> bool {
    uri.len() <= 1000
        && uri
            .bytes()
            .all(|b| b.is_ascii_graphic() && !matches!(b, b'#' | b'\\' | b'"'))
        && address(uri).is_some_and(|a| a.https || loopback(a.host))
}

/// Exact match, but any port on the member's own computer (RFC 8252 §7.3).
fn same_redirect(registered: &str, given: &str) -> bool {
    registered == given
        || match (address(registered), address(given)) {
            (Some(a), Some(b)) => {
                !a.https && !b.https && loopback(a.host) && a.host == b.host && a.rest == b.rest
            }
            _ => false,
        }
}

/// Register an agent. It can do nothing until a member allows it.
pub async fn register(db: &PgPool, r: Registration) -> OAuthResult<(String, String, Vec<String>)> {
    if r.redirect_uris.is_empty()
        || r.redirect_uris.len() > 10
        || !r.redirect_uris.iter().all(|u| valid_redirect(u))
    {
        return Err(OAuthError::new(
            "invalid_redirect_uri",
            "redirect_uris must be https, or http on localhost",
        ));
    }
    let name: String = r
        .client_name
        .as_deref()
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    let name = match name.trim() {
        "" => "AI agent".to_string(),
        n => n.to_string(),
    };
    sqlx::query(
        "DELETE FROM oauth_clients c WHERE created_at < now() - interval '1 day'
           AND NOT EXISTS (SELECT 1 FROM oauth_grants g WHERE g.client_id = c.id)",
    )
    .execute(db)
    .await?;
    let idle: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM oauth_clients c
         WHERE NOT EXISTS (SELECT 1 FROM oauth_grants g WHERE g.client_id = c.id)",
    )
    .fetch_one(db)
    .await?;
    if idle >= MAX_IDLE_CLIENTS {
        return Err(OAuthError::new(
            "temporarily_unavailable",
            "too many agents are waiting to be allowed; try again tomorrow",
        ));
    }
    let (id, _) = generate_token(CLIENT_PREFIX);
    sqlx::query("INSERT INTO oauth_clients (id, name, redirect_uris) VALUES ($1, $2, $3)")
        .bind(&id)
        .bind(&name)
        .bind(&r.redirect_uris)
        .execute(db)
        .await?;
    Ok((id, name, r.redirect_uris))
}

// ---------------------------------------------------------------- consent

/// What an agent asks for, as it sent it to the authorization page.
#[derive(Debug, Clone, Deserialize, IntoParams, ToSchema)]
#[into_params(parameter_in = Query)]
pub struct AuthorizeRequest {
    pub client_id: String,
    pub redirect_uri: String,
    pub response_type: String,
    pub code_challenge: String,
    pub code_challenge_method: String,
    pub state: Option<String>,
    pub resource: Option<String>,
}

/// Who asks, for the member to decide.
#[derive(Debug, Serialize, ToSchema)]
pub struct AgentRequest {
    /// The name it gave itself: anyone can claim any name.
    pub name: String,
    /// Where the member is sent back to: this can't be made up.
    pub returns_to: String,
    /// It runs on the member's own computer.
    pub local: bool,
    /// Whether the member may let it read logs.
    pub may_read_logs: bool,
    /// Whether the member's assistant may change things.
    pub may_write: bool,
    /// Go there to refuse.
    pub refuse_url: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct Allow {
    pub request: AuthorizeRequest,
    pub can_read: bool,
    pub can_write: bool,
    /// Delete, for one that may change things.
    #[serde(default)]
    pub can_delete: bool,
    pub can_logs: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Allowed {
    /// Go there: the agent gets its code.
    pub redirect_url: String,
}

fn redirect(uri: &str, issuer: &str, state: Option<&str>, answer: (&str, &str)) -> String {
    let mut pairs = vec![answer, ("iss", issuer)];
    if let Some(s) = state {
        pairs.push(("state", s));
    }
    let sep = if uri.contains('?') { '&' } else { '?' };
    format!("{uri}{sep}{}", query(&pairs))
}

/// Check a request. Nothing is sent to its address when that address isn't the agent's.
async fn check(db: &PgPool, issuer: &str, r: &AuthorizeRequest) -> Result<String> {
    let client: Option<(String, Vec<String>)> =
        sqlx::query_as("SELECT name, redirect_uris FROM oauth_clients WHERE id = $1")
            .bind(&r.client_id)
            .fetch_optional(db)
            .await?;
    let (name, uris) = client.ok_or_else(|| {
        Error::validation("this agent isn't known any more: connect it again from the agent")
    })?;
    if !valid_redirect(&r.redirect_uri) || !uris.iter().any(|u| same_redirect(u, &r.redirect_uri)) {
        return Err(Error::validation(
            "this agent gave an address that isn't its own",
        ));
    }
    if r.response_type != "code"
        || r.code_challenge_method != "S256"
        || r.code_challenge.len() != 43
    {
        return Err(Error::validation(
            "this agent signs in a way Homy doesn't support",
        ));
    }
    if r.resource.as_deref().is_some_and(|x| !is_mcp(issuer, x)) {
        return Err(Error::validation(
            "this agent asks for access to another server",
        ));
    }
    Ok(name)
}

fn is_mcp(issuer: &str, resource: &str) -> bool {
    resource.trim_end_matches('/') == format!("{issuer}/mcp")
}

fn may_read_logs(ctx: &AuthContext, admin: bool) -> bool {
    ctx.role == Role::Owner || admin
}

/// Allowing an agent takes the member themselves, signed in to the app: not another agent.
fn in_person(ctx: &AuthContext) -> Result<()> {
    match ctx.via {
        AuthVia::Session(_) => Ok(()),
        _ => Err(Error::Forbidden(
            "sign in to Homy to connect an agent".into(),
        )),
    }
}

pub async fn describe(
    db: &PgPool,
    ctx: &AuthContext,
    issuer: &str,
    r: &AuthorizeRequest,
) -> Result<AgentRequest> {
    in_person(ctx)?;
    let name = check(db, issuer, r).await?;
    let host = address(&r.redirect_uri).map(|a| a.host).unwrap_or_default();
    let admin = crate::instance::is_admin(db, ctx.user_id).await?;
    Ok(AgentRequest {
        name,
        returns_to: host.to_string(),
        local: loopback(host),
        may_read_logs: may_read_logs(ctx, admin),
        may_write: ctx.policy.assistant_can_write,
        refuse_url: redirect(
            &r.redirect_uri,
            issuer,
            r.state.as_deref(),
            ("error", "access_denied"),
        ),
    })
}

/// The member allows the agent, in the household they are in.
pub async fn allow(db: &PgPool, ctx: &AuthContext, issuer: &str, a: Allow) -> Result<Allowed> {
    in_person(ctx)?;
    check(db, issuer, &a.request).await?;
    let can_write = a.can_write && ctx.policy.assistant_can_write;
    let can_delete = a.can_delete && can_write;
    let can_read = a.can_read || can_write;
    if !can_read && !a.can_logs {
        return Err(Error::validation("choose what the agent may do"));
    }
    if a.can_logs && !may_read_logs(ctx, crate::instance::is_admin(db, ctx.user_id).await?) {
        return Err(Error::Forbidden(
            "only the household's owner and the installation's admins read logs".into(),
        ));
    }
    let grant = new_id();
    let (code, hash) = generate_token(CODE_PREFIX);
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO oauth_grants (id, client_id, user_id, household_id, can_read, can_write, can_delete,
           can_logs)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(grant)
    .bind(&a.request.client_id)
    .bind(ctx.user_id)
    .bind(ctx.household_id)
    .bind(can_read)
    .bind(can_write)
    .bind(can_delete)
    .bind(a.can_logs)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO oauth_codes (code_hash, grant_id, redirect_uri, challenge, expires_at)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(hash)
    .bind(grant)
    .bind(&a.request.redirect_uri)
    .bind(&a.request.code_challenge)
    .bind(Utc::now() + Duration::minutes(CODE_MINUTES))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Allowed {
        redirect_url: redirect(
            &a.request.redirect_uri,
            issuer,
            a.request.state.as_deref(),
            ("code", &code),
        ),
    })
}

// ---------------------------------------------------------------- tokens

#[derive(Debug, Deserialize)]
pub struct TokenRequest {
    pub grant_type: String,
    pub client_id: Option<String>,
    pub code: Option<String>,
    pub redirect_uri: Option<String>,
    pub code_verifier: Option<String>,
    pub refresh_token: Option<String>,
    pub resource: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TokenAnswer {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
    pub refresh_token: String,
}

async fn issue(tx: &mut sqlx::PgConnection, grant: Uuid) -> OAuthResult<TokenAnswer> {
    let (access, access_hash) = generate_token(ACCESS_PREFIX);
    let (refresh, refresh_hash) = generate_token(REFRESH_PREFIX);
    // What can't be used any more goes; used refresh tokens stay until they expire, to notice
    // when one comes back.
    sqlx::query("DELETE FROM oauth_tokens WHERE grant_id = $1 AND expires_at < now()")
        .bind(grant)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO oauth_tokens (token_hash, grant_id, kind, expires_at)
         VALUES ($1, $3, 'access', $4), ($2, $3, 'refresh', $5)",
    )
    .bind(access_hash)
    .bind(refresh_hash)
    .bind(grant)
    .bind(Utc::now() + Duration::seconds(ACCESS_SECS))
    .bind(Utc::now() + Duration::days(REFRESH_DAYS))
    .execute(&mut *tx)
    .await?;
    Ok(TokenAnswer {
        access_token: access,
        token_type: "Bearer",
        expires_in: ACCESS_SECS,
        refresh_token: refresh,
    })
}

async fn revoke_grant(tx: &mut sqlx::PgConnection, grant: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE oauth_grants SET revoked_at = coalesce(revoked_at, now()) WHERE id = $1")
        .bind(grant)
        .execute(tx)
        .await?;
    Ok(())
}

pub async fn token(db: &PgPool, issuer: &str, r: TokenRequest) -> OAuthResult<TokenAnswer> {
    if r.resource.as_deref().is_some_and(|x| !is_mcp(issuer, x)) {
        return Err(OAuthError::new("invalid_target", "unknown resource"));
    }
    match r.grant_type.as_str() {
        "authorization_code" => exchange(db, r).await,
        "refresh_token" => refresh(db, r).await,
        _ => Err(OAuthError::new(
            "unsupported_grant_type",
            "use authorization_code or refresh_token",
        )),
    }
}

async fn exchange(db: &PgPool, r: TokenRequest) -> OAuthResult<TokenAnswer> {
    let invalid = || OAuthError::new("invalid_grant", "the code is wrong, used or expired");
    let (Some(code), Some(verifier), Some(uri), Some(client)) =
        (r.code, r.code_verifier, r.redirect_uri, r.client_id)
    else {
        return Err(OAuthError::new(
            "invalid_request",
            "code, code_verifier, redirect_uri and client_id are required",
        ));
    };
    #[derive(FromRow)]
    struct Code {
        grant_id: Uuid,
        redirect_uri: String,
        challenge: String,
        expires_at: DateTime<Utc>,
        used_at: Option<DateTime<Utc>>,
        client_id: String,
        revoked_at: Option<DateTime<Utc>>,
    }
    let mut tx = db.begin().await?;
    let c: Code = sqlx::query_as(
        "SELECT c.grant_id, c.redirect_uri, c.challenge, c.expires_at, c.used_at, g.client_id,
                g.revoked_at
         FROM oauth_codes c JOIN oauth_grants g ON g.id = c.grant_id
         WHERE c.code_hash = $1 FOR UPDATE OF c",
    )
    .bind(hash_token(&code))
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(invalid)?;
    if c.client_id != client {
        return Err(invalid());
    }
    if c.used_at.is_some() {
        // Someone else has the code: what it gave stops working.
        revoke_grant(&mut tx, c.grant_id).await?;
        tx.commit().await?;
        tracing::warn!(grant = %c.grant_id, "an agent's sign-in code was used twice: disconnected");
        return Err(invalid());
    }
    if c.revoked_at.is_some()
        || c.expires_at < Utc::now()
        || c.redirect_uri != uri
        || challenge(&verifier) != c.challenge
    {
        return Err(invalid());
    }
    sqlx::query("UPDATE oauth_codes SET used_at = now() WHERE code_hash = $1")
        .bind(hash_token(&code))
        .execute(&mut *tx)
        .await?;
    let t = issue(&mut tx, c.grant_id).await?;
    tx.commit().await?;
    Ok(t)
}

async fn refresh(db: &PgPool, r: TokenRequest) -> OAuthResult<TokenAnswer> {
    let invalid = || OAuthError::new("invalid_grant", "sign in again");
    let Some(token) = r.refresh_token else {
        return Err(OAuthError::new(
            "invalid_request",
            "refresh_token is required",
        ));
    };
    #[derive(FromRow)]
    struct Token {
        grant_id: Uuid,
        expires_at: DateTime<Utc>,
        used_at: Option<DateTime<Utc>>,
        client_id: String,
        revoked_at: Option<DateTime<Utc>>,
    }
    let mut tx = db.begin().await?;
    let t: Token = sqlx::query_as(
        "SELECT t.grant_id, t.expires_at, t.used_at, g.client_id, g.revoked_at
         FROM oauth_tokens t JOIN oauth_grants g ON g.id = t.grant_id
         WHERE t.token_hash = $1 AND t.kind = 'refresh' FOR UPDATE",
    )
    .bind(hash_token(&token))
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(invalid)?;
    if t.revoked_at.is_some()
        || t.expires_at < Utc::now()
        || r.client_id.is_some_and(|c| c != t.client_id)
    {
        return Err(invalid());
    }
    if let Some(used) = t.used_at
        && Utc::now() - used > Duration::seconds(REUSE_SECS)
    {
        revoke_grant(&mut tx, t.grant_id).await?;
        tx.commit().await?;
        tracing::warn!(grant = %t.grant_id, "an agent's old token came back: disconnected");
        return Err(invalid());
    }
    sqlx::query("UPDATE oauth_tokens SET used_at = coalesce(used_at, now()) WHERE token_hash = $1")
        .bind(hash_token(&token))
        .execute(&mut *tx)
        .await?;
    let answer = issue(&mut tx, t.grant_id).await?;
    tx.commit().await?;
    Ok(answer)
}

/// Give up a token: the agent is disconnected. Unknown tokens are fine (RFC 7009).
pub async fn revoke(db: &PgPool, token: &str) -> OAuthResult<()> {
    sqlx::query(
        "UPDATE oauth_grants SET revoked_at = coalesce(revoked_at, now())
         WHERE id = (SELECT grant_id FROM oauth_tokens WHERE token_hash = $1)",
    )
    .bind(hash_token(token))
    .execute(db)
    .await?;
    Ok(())
}

/// The member an agent acts for, from its access token. For the MCP endpoint only.
pub async fn authenticate(db: &PgPool, token: &str) -> Result<AuthContext> {
    let row: Option<(Uuid, Uuid, Uuid, bool, bool, bool, bool)> = sqlx::query_as(
        "UPDATE oauth_grants g SET last_used_at = now()
         FROM oauth_tokens t
         WHERE t.token_hash = $1 AND t.kind = 'access' AND t.expires_at > now()
           AND g.id = t.grant_id AND g.revoked_at IS NULL
         RETURNING g.id, g.user_id, g.household_id, g.can_read, g.can_write, g.can_delete,
           g.can_logs",
    )
    .bind(hash_token(token))
    .fetch_optional(db)
    .await?;
    let (id, user, household, read, write, delete, logs) =
        row.ok_or_else(|| Error::Unauthorized("invalid or expired token".into()))?;
    let mut ctx = crate::members::context_via(db, household, user, AuthVia::Agent(id)).await?;
    ctx.policy.assistant_can_write &= write;
    ctx.rights = auth::AgentRights {
        tools: read,
        delete,
        logs,
    };
    Ok(ctx)
}

// ---------------------------------------------------------------- connected agents

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct ConnectedAgent {
    pub id: Uuid,
    pub name: String,
    pub can_read: bool,
    pub can_write: bool,
    pub can_delete: bool,
    pub can_logs: bool,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

/// The agents the member allowed in this household that finished connecting.
pub async fn list(db: &PgPool, ctx: &AuthContext) -> Result<Vec<ConnectedAgent>> {
    Ok(sqlx::query_as(
        "SELECT g.id, c.name, g.can_read, g.can_write, g.can_delete, g.can_logs, g.created_at, g.last_used_at
         FROM oauth_grants g JOIN oauth_clients c ON c.id = g.client_id
         WHERE g.user_id = $1 AND g.household_id = $2 AND g.revoked_at IS NULL
           AND EXISTS (SELECT 1 FROM oauth_tokens t
                       WHERE t.grant_id = g.id AND t.expires_at > now())
         ORDER BY g.created_at DESC",
    )
    .bind(ctx.user_id)
    .bind(ctx.household_id)
    .fetch_all(db)
    .await?)
}

pub async fn disconnect(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    let r = sqlx::query(
        "UPDATE oauth_grants SET revoked_at = now()
         WHERE id = $1 AND user_id = $2 AND household_id = $3 AND revoked_at IS NULL",
    )
    .bind(id)
    .bind(ctx.user_id)
    .bind(ctx.household_id)
    .execute(db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("agent"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirects_go_to_the_agent_only() {
        for ok in [
            "https://claude.ai/api/mcp/auth_callback",
            "http://localhost:3118/callback",
            "http://127.0.0.1/callback",
            "http://[::1]:9/cb",
        ] {
            assert!(valid_redirect(ok), "{ok}");
        }
        for bad in [
            "http://example.com/cb",
            "javascript:alert(1)",
            "https://claude.ai@evil.example/cb",
            "https://claude.ai\\@evil.example/cb",
            "https://claude.ai/cb#x",
            "http://localhost.evil.example/cb",
            "http://localhost:80@evil.example/",
            "https:///cb",
            "https://a b/",
        ] {
            assert!(!valid_redirect(bad), "{bad}");
        }
        assert!(same_redirect(
            "http://localhost/callback",
            "http://localhost:3118/callback"
        ));
        assert!(!same_redirect(
            "http://localhost/callback",
            "http://localhost:1/other"
        ));
        assert!(!same_redirect(
            "http://localhost/callback",
            "http://127.0.0.1/callback"
        ));
        assert!(!same_redirect(
            "https://claude.ai/cb",
            "https://claude.ai:444/cb"
        ));
    }
}
