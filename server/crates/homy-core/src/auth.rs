//! Accounts, sessions, API tokens and request authentication.

use crate::members::{ACCESS_COLUMNS, AccessRow, MemberPolicy};
use crate::{Error, Result, apps::AppSet, households::Role, new_id};
use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

pub const SESSION_PREFIX: &str = "hs_";
pub const API_TOKEN_PREFIX: &str = "hk_";
/// App passwords: tokens that only sign in to CalDAV.
pub const APP_PASSWORD_PREFIX: &str = "hdav_";
const SESSION_DAYS: i64 = 30;
/// The shortest password at registration, unless the server is configured otherwise.
pub const MIN_PASSWORD: usize = 10;

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
}

/// Who is making a request, and for which household.
#[derive(Debug, Clone)]
pub struct AuthContext {
    pub user_id: Uuid,
    pub household_id: Uuid,
    pub role: Role,
    pub via: AuthVia,
    /// The apps this member can use: the household's apps minus the member's own.
    pub apps: AppSet,
    /// What the owner lets this member use.
    pub policy: MemberPolicy,
    /// Child members whose private items this member supervises (owner and admins).
    pub supervised: Vec<Uuid>,
    /// The spaces this member sees and edits.
    pub spaces: crate::spaces::Access,
    /// What this way of signing in gives an agent, never more than the member has.
    pub rights: AgentRights,
}

/// What an agent may use on the MCP endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentRights {
    /// The household's tools.
    pub tools: bool,
    /// Deleting, for one that may change things.
    pub delete: bool,
    /// The logs, for owners and installation admins.
    pub logs: bool,
}

impl Default for AgentRights {
    fn default() -> Self {
        Self {
            tools: true,
            delete: true,
            logs: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthVia {
    Session(Uuid),
    ApiToken(Uuid),
    /// An agent the member allowed (its grant), on the MCP endpoint only.
    Agent(Uuid),
    /// An external app the member has open (its installation), on `/api/ext/v1` only.
    App(Uuid),
    /// A chat channel or a background job acting for the member.
    Internal,
}

impl AuthContext {
    pub fn require(&self, min: Role) -> Result<()> {
        if self.role >= min {
            Ok(())
        } else {
            Err(Error::Forbidden(
                format!("requires {min:?} role").to_lowercase(),
            ))
        }
    }
}

pub fn hash_password(password: &str) -> Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(Error::internal)
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| {
            Argon2::default()
                .verify_password(password.as_bytes(), &h)
                .is_ok()
        })
        .unwrap_or(false)
}

/// Returns `(plaintext, sha256)`. Only the hash is stored.
pub fn generate_token(prefix: &str) -> (String, Vec<u8>) {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    let token = format!("{prefix}{}", URL_SAFE_NO_PAD.encode(bytes));
    let hash = hash_token(&token);
    (token, hash)
}

pub fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RegisterInput {
    pub email: String,
    pub name: String,
    pub password: String,
    /// Name of the household to create. Ignored when `invite_code` is given.
    pub household_name: Option<String>,
    pub invite_code: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuthSession {
    pub token: String,
    pub user: User,
}

fn validate_registration(input: &RegisterInput, min_password: usize) -> Result<()> {
    let email = input.email.trim();
    if !email.contains('@') || email.len() < 3 {
        return Err(Error::validation("invalid email"));
    }
    if input.name.trim().is_empty() {
        return Err(Error::validation("name is required"));
    }
    if input.password.chars().count() < min_password {
        return Err(Error::validation(format!(
            "password must be at least {min_password} characters"
        )));
    }
    Ok(())
}

pub async fn register(
    db: &PgPool,
    input: RegisterInput,
    allow_signup: bool,
    min_password: usize,
    user_agent: Option<String>,
) -> Result<AuthSession> {
    validate_registration(&input, min_password)?;
    let mut tx = db.begin().await?;
    // Serialize first-user registration.
    sqlx::query("LOCK TABLE users IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await?;
    let user_count: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&mut *tx)
        .await?;

    let signup = crate::instance::settings_in(&mut tx, allow_signup)
        .await?
        .signup;
    if input.invite_code.is_none()
        && user_count > 0
        && signup == crate::instance::Signup::InviteOnly
    {
        return Err(Error::Forbidden("registration requires an invite".into()));
    }

    let password_hash = hash_password(&input.password)?;
    let user: User = sqlx::query_as(
        "INSERT INTO users (id, email, name, password_hash) VALUES ($1, $2, $3, $4)
         RETURNING id, email, name, created_at",
    )
    .bind(new_id())
    .bind(input.email.trim())
    .bind(input.name.trim())
    .bind(password_hash)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| match Error::from(e) {
        Error::Conflict(_) => Error::Conflict("an account with this email already exists".into()),
        other => other,
    })?;
    // The first account administers the installation.
    if user_count == 0 {
        sqlx::query("UPDATE users SET is_admin = true WHERE id = $1")
            .bind(user.id)
            .execute(&mut *tx)
            .await?;
    }

    let _household_id = match &input.invite_code {
        Some(code) => crate::households::redeem_invite(&mut tx, user.id, code).await?,
        None => {
            let name = input
                .household_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Home");
            crate::households::create_in_tx(&mut tx, user.id, name).await?
        }
    };

    let token = create_session(&mut tx, user.id, user_agent).await?;
    homy_logs::set(|d| d.user_id = Some(user.id));
    tx.commit().await?;
    Ok(AuthSession { token, user })
}

async fn create_session(
    tx: &mut sqlx::PgConnection,
    user_id: Uuid,
    user_agent: Option<String>,
) -> Result<String> {
    let (token, hash) = generate_token(SESSION_PREFIX);
    sqlx::query(
        "INSERT INTO sessions (id, user_id, token_hash, user_agent, expires_at)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(new_id())
    .bind(user_id)
    .bind(hash)
    .bind(user_agent)
    .bind(Utc::now() + Duration::days(SESSION_DAYS))
    .execute(tx)
    .await?;
    Ok(token)
}

pub async fn login(
    db: &PgPool,
    email: &str,
    password: &str,
    user_agent: Option<String>,
) -> Result<AuthSession> {
    #[derive(FromRow)]
    struct Row {
        id: Uuid,
        email: String,
        name: String,
        created_at: DateTime<Utc>,
        password_hash: String,
    }
    let row: Option<Row> = sqlx::query_as(
        "SELECT id, email, name, created_at, password_hash FROM users WHERE lower(email) = lower($1)",
    )
    .bind(email.trim())
    .fetch_optional(db)
    .await?;
    let invalid = || Error::Unauthorized("invalid email or password".into());
    let row = row.ok_or_else(invalid)?;
    homy_logs::set(|d| d.user_id = Some(row.id));
    if !verify_password(password, &row.password_hash) {
        return Err(invalid());
    }
    let mut conn = db.acquire().await?;
    let token = create_session(&mut conn, row.id, user_agent).await?;
    Ok(AuthSession {
        token,
        user: User {
            id: row.id,
            email: row.email,
            name: row.name,
            created_at: row.created_at,
        },
    })
}

pub async fn logout(db: &PgPool, session_id: Uuid) -> Result<()> {
    sqlx::query("UPDATE sessions SET revoked_at = now() WHERE id = $1")
        .bind(session_id)
        .execute(db)
        .await?;
    Ok(())
}

/// The user behind a session token, whatever households they are in (or none). Extends the
/// session like [`authenticate`] does.
pub async fn session_user(db: &PgPool, token: &str) -> Result<(Uuid, Uuid)> {
    let unauthorized = || Error::Unauthorized("invalid or expired token".into());
    if !token.starts_with(SESSION_PREFIX) {
        return Err(unauthorized());
    }
    let row: Option<(Uuid, Uuid, DateTime<Utc>)> = sqlx::query_as(
        "SELECT id, user_id, expires_at FROM sessions
         WHERE token_hash = $1 AND revoked_at IS NULL AND expires_at > now()",
    )
    .bind(hash_token(token))
    .fetch_optional(db)
    .await?;
    let (session_id, user_id, expires_at) = row.ok_or_else(unauthorized)?;
    homy_logs::set(|d| d.user_id = Some(user_id));
    if expires_at - Utc::now() < Duration::days(SESSION_DAYS / 2) {
        sqlx::query("UPDATE sessions SET expires_at = $2 WHERE id = $1")
            .bind(session_id)
            .bind(Utc::now() + Duration::days(SESSION_DAYS))
            .execute(db)
            .await?;
    }
    Ok((session_id, user_id))
}

/// Resolve a bearer token (+ optional requested household) into an [`AuthContext`].
pub async fn authenticate(
    db: &PgPool,
    token: &str,
    requested_household: Option<Uuid>,
) -> Result<AuthContext> {
    let unauthorized = || Error::Unauthorized("invalid or expired token".into());
    let hash = hash_token(token);

    if token.starts_with(API_TOKEN_PREFIX) {
        let row: Option<(Uuid, Uuid, Uuid, bool)> = sqlx::query_as(
            "UPDATE api_tokens t SET last_used_at = now()
             FROM household_members m
             WHERE t.token_hash = $1 AND t.revoked_at IS NULL AND t.scope = 'api'
               AND m.household_id = t.household_id AND m.user_id = t.user_id
             RETURNING t.id, t.user_id, t.household_id, t.can_logs",
        )
        .bind(&hash)
        .fetch_optional(db)
        .await?;
        let (id, user_id, token_household, can_logs) = row.ok_or_else(unauthorized)?;
        if requested_household.is_some_and(|h| h != token_household) {
            return Err(Error::Forbidden(
                "this token belongs to another household".into(),
            ));
        }
        let access: AccessRow = sqlx::query_as(&format!(
            "SELECT {ACCESS_COLUMNS} FROM api_tokens t
             JOIN household_members m ON m.household_id = t.household_id AND m.user_id = t.user_id
             JOIN households h ON h.id = m.household_id
             WHERE t.id = $1"
        ))
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(unauthorized)?;
        let mut ctx = access
            .into_context(db, user_id, AuthVia::ApiToken(id))
            .await?;
        ctx.rights.logs = can_logs;
        return Ok(ctx);
    }

    let (session_id, user_id) = session_user(db, token).await?;

    // Without a choice, the household used last, preferring those where guest access has not
    // ended.
    let membership: Option<AccessRow> = sqlx::query_as(&format!(
        "SELECT {ACCESS_COLUMNS} FROM household_members m
         JOIN households h ON h.id = m.household_id
         WHERE m.user_id = $1 AND ($2::uuid IS NULL OR m.household_id = $2)
         ORDER BY coalesce(m.access_until < current_date, false),
                  m.last_used_at DESC NULLS LAST, m.joined_at
         LIMIT 1"
    ))
    .bind(user_id)
    .bind(requested_household)
    .fetch_optional(db)
    .await?;
    let access = membership.ok_or_else(|| {
        Error::Forbidden(if requested_household.is_some() {
            "not a member of this household".into()
        } else {
            "you are not a member of any household".into()
        })
    })?;
    access
        .into_context(db, user_id, AuthVia::Session(session_id))
        .await
}

/// Sign in to CalDAV with the member's email and an app password.
pub async fn authenticate_dav(db: &PgPool, email: &str, password: &str) -> Result<AuthContext> {
    let unauthorized = || Error::Unauthorized("wrong email or app password".into());
    if !password.starts_with(APP_PASSWORD_PREFIX) {
        return Err(unauthorized());
    }
    let row: Option<(Uuid, Uuid)> = sqlx::query_as(
        "UPDATE api_tokens t SET last_used_at = now()
         FROM users u, household_members m
         WHERE t.token_hash = $1 AND t.revoked_at IS NULL AND t.scope = 'dav'
           AND u.id = t.user_id AND lower(u.email) = lower($2)
           AND m.household_id = t.household_id AND m.user_id = t.user_id
         RETURNING t.id, t.user_id",
    )
    .bind(hash_token(password))
    .bind(email.trim())
    .fetch_optional(db)
    .await?;
    let (id, user_id) = row.ok_or_else(unauthorized)?;
    let access: AccessRow = sqlx::query_as(&format!(
        "SELECT {ACCESS_COLUMNS} FROM api_tokens t
         JOIN household_members m ON m.household_id = t.household_id AND m.user_id = t.user_id
         JOIN households h ON h.id = m.household_id
         WHERE t.id = $1"
    ))
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or_else(unauthorized)?;
    access
        .into_context(db, user_id, AuthVia::ApiToken(id))
        .await
}

// ---------- API tokens ----------

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct ApiToken {
    pub id: Uuid,
    pub name: String,
    /// First characters of the token, to recognise it.
    pub prefix: String,
    /// Agents using it on the MCP endpoint may read logs.
    pub can_logs: bool,
    pub last_used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CreatedApiToken {
    #[serde(flatten)]
    pub token: ApiToken,
    /// The secret. Shown only once.
    pub secret: String,
}

pub async fn create_api_token(
    db: &PgPool,
    ctx: &AuthContext,
    name: &str,
    can_logs: bool,
) -> Result<CreatedApiToken> {
    if can_logs {
        // Or a token could make one with more rights than its own.
        if !matches!(ctx.via, AuthVia::Session(_)) {
            return Err(Error::Forbidden(
                "sign in to Homy to make a token that reads logs".into(),
            ));
        }
        if ctx.role != Role::Owner && !crate::instance::is_admin(db, ctx.user_id).await? {
            return Err(Error::Forbidden(
                "only the household's owner and the installation's admins read logs".into(),
            ));
        }
    }
    create_token(db, ctx, name, "api", can_logs).await
}

/// An app password: signs in to CalDAV (with the member's email), nothing else.
pub async fn create_app_password(
    db: &PgPool,
    ctx: &AuthContext,
    name: &str,
) -> Result<CreatedApiToken> {
    create_token(db, ctx, name, "dav", false).await
}

async fn create_token(
    db: &PgPool,
    ctx: &AuthContext,
    name: &str,
    scope: &str,
    can_logs: bool,
) -> Result<CreatedApiToken> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::validation("name is required"));
    }
    let (secret, hash) = generate_token(if scope == "dav" {
        APP_PASSWORD_PREFIX
    } else {
        API_TOKEN_PREFIX
    });
    let prefix: String = secret.chars().take(10).collect();
    let token: ApiToken = sqlx::query_as(
        "INSERT INTO api_tokens (id, user_id, household_id, name, prefix, token_hash, scope, can_logs)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, name, prefix, can_logs, last_used_at, created_at",
    )
    .bind(new_id())
    .bind(ctx.user_id)
    .bind(ctx.household_id)
    .bind(name)
    .bind(prefix)
    .bind(hash)
    .bind(scope)
    .bind(can_logs)
    .fetch_one(db)
    .await?;
    Ok(CreatedApiToken { token, secret })
}

pub async fn list_api_tokens(db: &PgPool, ctx: &AuthContext) -> Result<Vec<ApiToken>> {
    list_tokens(db, ctx, "api").await
}

pub async fn list_app_passwords(db: &PgPool, ctx: &AuthContext) -> Result<Vec<ApiToken>> {
    list_tokens(db, ctx, "dav").await
}

async fn list_tokens(db: &PgPool, ctx: &AuthContext, scope: &str) -> Result<Vec<ApiToken>> {
    Ok(sqlx::query_as(
        "SELECT id, name, prefix, can_logs, last_used_at, created_at FROM api_tokens
         WHERE user_id = $1 AND household_id = $2 AND revoked_at IS NULL AND scope = $3
         ORDER BY created_at DESC",
    )
    .bind(ctx.user_id)
    .bind(ctx.household_id)
    .bind(scope)
    .fetch_all(db)
    .await?)
}

pub async fn revoke_api_token(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    revoke_token(db, ctx, id, "api").await
}

pub async fn revoke_app_password(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    revoke_token(db, ctx, id, "dav").await
}

async fn revoke_token(db: &PgPool, ctx: &AuthContext, id: Uuid, scope: &str) -> Result<()> {
    let r = sqlx::query(
        "UPDATE api_tokens SET revoked_at = now()
         WHERE id = $1 AND user_id = $2 AND household_id = $3 AND revoked_at IS NULL AND scope = $4",
    )
    .bind(id)
    .bind(ctx.user_id)
    .bind(ctx.household_id)
    .bind(scope)
    .execute(db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("token"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_roundtrip() {
        let h = hash_password("correct horse battery").unwrap();
        assert!(verify_password("correct horse battery", &h));
        assert!(!verify_password("wrong", &h));
        assert!(!verify_password("x", "not-a-hash"));
    }

    #[test]
    fn tokens_are_prefixed_and_hashed() {
        let (t, h) = generate_token(SESSION_PREFIX);
        assert!(t.starts_with("hs_"));
        assert_eq!(h, hash_token(&t));
        assert_ne!(generate_token(SESSION_PREFIX).0, t);
    }
}
