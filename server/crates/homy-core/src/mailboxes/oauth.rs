//! "Sign in with Google / Microsoft" for a mailbox: the installation's OAuth clients, the
//! authorization code flow with PKCE, and access tokens for IMAP (XOAUTH2).

use super::{Monitor, imap};
use crate::{Error, Result, auth::AuthContext, instance, secret::ServerKey};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64URL};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, types::Json};
use std::time::Duration;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Google,
    Microsoft,
}

impl Provider {
    pub fn as_str(self) -> &'static str {
        match self {
            Provider::Google => "google",
            Provider::Microsoft => "microsoft",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "google" => Ok(Provider::Google),
            "microsoft" => Ok(Provider::Microsoft),
            _ => Err(Error::not_found("provider")),
        }
    }

    fn authorize_url(self, tenant: &str) -> String {
        match self {
            Provider::Google => "https://accounts.google.com/o/oauth2/v2/auth".into(),
            Provider::Microsoft => {
                format!("https://login.microsoftonline.com/{tenant}/oauth2/v2.0/authorize")
            }
        }
    }

    fn token_url(self, tenant: &str) -> String {
        match self {
            Provider::Google => "https://oauth2.googleapis.com/token".into(),
            Provider::Microsoft => {
                format!("https://login.microsoftonline.com/{tenant}/oauth2/v2.0/token")
            }
        }
    }

    fn scope(self) -> &'static str {
        match self {
            Provider::Google => "https://mail.google.com/ openid email",
            Provider::Microsoft => {
                "https://outlook.office.com/IMAP.AccessAsUser.All offline_access openid email"
            }
        }
    }

    /// IMAP host and port.
    pub fn imap(self) -> (&'static str, u16) {
        match self {
            Provider::Google => ("imap.gmail.com", 993),
            Provider::Microsoft => ("outlook.office365.com", 993),
        }
    }
}

// ---------------------------------------------------------------- installation clients

#[derive(Debug, Serialize, ToSchema)]
pub struct OAuthClient {
    pub provider: Provider,
    pub client_id: String,
    /// Microsoft only: `common`, `consumers`, `organizations` or a tenant id.
    pub tenant: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MailSignIn {
    pub clients: Vec<OAuthClient>,
    /// The redirect URI to register with Google and Microsoft.
    pub redirect_uri: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetOAuthClient {
    pub client_id: String,
    pub client_secret: String,
    pub tenant: Option<String>,
}

pub async fn clients(db: &PgPool) -> Result<Vec<OAuthClient>> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT provider, client_id, tenant FROM mail_oauth_clients ORDER BY provider",
    )
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|(p, client_id, tenant)| {
            Ok(OAuthClient {
                provider: Provider::parse(&p)?,
                client_id,
                tenant,
            })
        })
        .collect()
}

pub async fn sign_in_settings(
    db: &PgPool,
    user_id: Uuid,
    redirect_uri: String,
) -> Result<MailSignIn> {
    instance::require_admin(db, user_id).await?;
    Ok(MailSignIn {
        clients: clients(db).await?,
        redirect_uri,
    })
}

pub async fn set_client(
    db: &PgPool,
    key: &ServerKey,
    user_id: Uuid,
    provider: Provider,
    input: SetOAuthClient,
) -> Result<()> {
    instance::require_admin(db, user_id).await?;
    let client_id = input.client_id.trim();
    let secret = input.client_secret.trim();
    if client_id.is_empty() || secret.is_empty() {
        return Err(Error::validation("the client id and secret are required"));
    }
    let tenant = input
        .tenant
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or("common");
    if !tenant
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
    {
        return Err(Error::validation("the tenant isn't valid"));
    }
    sqlx::query(
        "INSERT INTO mail_oauth_clients (provider, client_id, client_secret, tenant)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (provider) DO UPDATE SET client_id = $2, client_secret = $3, tenant = $4,
             updated_at = now()",
    )
    .bind(provider.as_str())
    .bind(client_id)
    .bind(key.seal(secret.as_bytes()))
    .bind(tenant)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn remove_client(db: &PgPool, user_id: Uuid, provider: Provider) -> Result<()> {
    instance::require_admin(db, user_id).await?;
    sqlx::query("DELETE FROM mail_oauth_clients WHERE provider = $1")
        .bind(provider.as_str())
        .execute(db)
        .await?;
    Ok(())
}

struct Client {
    id: String,
    secret: String,
    tenant: String,
}

async fn client(db: &PgPool, key: &ServerKey, provider: Provider) -> Result<Client> {
    let row: Option<(String, Vec<u8>, String)> = sqlx::query_as(
        "SELECT client_id, client_secret, tenant FROM mail_oauth_clients WHERE provider = $1",
    )
    .bind(provider.as_str())
    .fetch_optional(db)
    .await?;
    let (id, secret, tenant) = row.ok_or_else(|| {
        Error::Conflict(format!(
            "sign-in with {} isn't set up on this installation",
            match provider {
                Provider::Google => "Google",
                Provider::Microsoft => "Microsoft",
            }
        ))
    })?;
    let secret = String::from_utf8(key.open(&secret)?).map_err(Error::internal)?;
    Ok(Client { id, secret, tenant })
}

// ---------------------------------------------------------------- sign-in flow

/// How long a sign-in may take.
const PENDING_MINUTES: i32 = 15;

fn random(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    rand::thread_rng().fill_bytes(&mut b);
    B64URL.encode(b)
}

fn challenge(verifier: &str) -> String {
    B64URL.encode(Sha256::digest(verifier.as_bytes()))
}

fn authorize_url(
    provider: Provider,
    client_id: &str,
    tenant: &str,
    redirect_uri: &str,
    state: &str,
    verifier: &str,
) -> String {
    let mut url = reqwest::Url::parse(&provider.authorize_url(tenant)).expect("a valid URL");
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("client_id", client_id)
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("scope", provider.scope())
            .append_pair("state", state)
            .append_pair("code_challenge", &challenge(verifier))
            .append_pair("code_challenge_method", "S256");
        match provider {
            Provider::Google => {
                q.append_pair("access_type", "offline")
                    .append_pair("prompt", "consent");
            }
            Provider::Microsoft => {
                q.append_pair("prompt", "select_account");
            }
        }
    }
    url.into()
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StartSignIn {
    #[serde(default)]
    pub lookback_days: i32,
    #[serde(default)]
    pub monitors: Vec<Monitor>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SignInUrl {
    /// Open this page; it comes back to Homy, which adds the address.
    pub url: String,
}

pub async fn start(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    provider: Provider,
    redirect_uri: &str,
    input: StartSignIn,
) -> Result<SignInUrl> {
    super::may_connect(ctx)?;
    super::check_monitors(&input.monitors, ctx.apps)?;
    super::check_lookback(input.lookback_days)?;
    let c = client(db, key, provider).await?;
    sqlx::query(&format!(
        "DELETE FROM mailbox_oauth_pending
         WHERE created_at < now() - interval '{PENDING_MINUTES} minutes'"
    ))
    .execute(db)
    .await?;
    let state = random(32);
    let verifier = random(48);
    sqlx::query(
        "INSERT INTO mailbox_oauth_pending
             (state, household_id, user_id, provider, verifier, redirect_uri, lookback_days, monitors)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(&state)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(provider.as_str())
    .bind(&verifier)
    .bind(redirect_uri)
    .bind(input.lookback_days)
    .bind(Json(&input.monitors))
    .execute(db)
    .await?;
    Ok(SignInUrl {
        url: authorize_url(provider, &c.id, &c.tenant, redirect_uri, &state, &verifier),
    })
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: Option<String>,
    id_token: Option<String>,
}

#[derive(Deserialize)]
struct TokenError {
    error: String,
    error_description: Option<String>,
}

fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .expect("a client")
}

async fn token_request(url: &str, form: &[(&str, &str)]) -> Result<Tokens> {
    let resp = http()
        .post(url)
        .form(form)
        .send()
        .await
        .map_err(|e| Error::Unavailable(format!("the sign-in server can't be reached: {e}")))?;
    let ok = resp.status().is_success();
    let body = resp.bytes().await.map_err(Error::internal)?;
    if ok {
        serde_json::from_slice(&body).map_err(Error::internal)
    } else {
        let msg = serde_json::from_slice::<TokenError>(&body)
            .map(|e| e.error_description.unwrap_or(e.error))
            .unwrap_or_else(|_| "the sign-in was refused".into());
        Err(Error::validation(msg))
    }
}

/// The email address in an id_token (it came straight from the token endpoint over TLS, so its
/// signature isn't checked again).
pub fn address_in_id_token(id_token: &str) -> Option<String> {
    let payload = id_token.split('.').nth(1)?;
    let claims: serde_json::Value =
        serde_json::from_slice(&B64URL.decode(payload.trim_end_matches('=')).ok()?).ok()?;
    ["email", "preferred_username", "upn"]
        .iter()
        .filter_map(|k| claims[*k].as_str())
        .map(|s| s.trim().to_lowercase())
        .find(|s| s.contains('@'))
}

/// Finish a sign-in: exchange the code, check IMAP, and save the mailbox. Returns its address.
pub async fn complete(db: &PgPool, key: &ServerKey, state: &str, code: &str) -> Result<String> {
    #[allow(clippy::type_complexity)]
    let pending: Option<(Uuid, Uuid, String, String, String, i32, Json<Vec<Monitor>>)> =
        sqlx::query_as(&format!(
        "DELETE FROM mailbox_oauth_pending
         WHERE state = $1 AND created_at > now() - interval '{PENDING_MINUTES} minutes'
         RETURNING household_id, user_id, provider, verifier, redirect_uri, lookback_days, monitors"
    ))
        .bind(state)
        .fetch_optional(db)
        .await?;
    let (household_id, user_id, provider, verifier, redirect_uri, lookback_days, monitors) =
        pending
            .ok_or_else(|| Error::validation("this sign-in has expired: start again from Homy"))?;
    let provider = Provider::parse(&provider)?;
    let c = client(db, key, provider).await?;
    let tokens = token_request(
        &provider.token_url(&c.tenant),
        &[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", &redirect_uri),
            ("client_id", &c.id),
            ("client_secret", &c.secret),
            ("code_verifier", &verifier),
        ],
    )
    .await?;
    let refresh = tokens
        .refresh_token
        .ok_or_else(|| Error::validation("the provider gave no lasting access: sign in again"))?;
    let address = tokens
        .id_token
        .as_deref()
        .and_then(address_in_id_token)
        .ok_or_else(|| Error::validation("the provider didn't say which address this is"))?;
    let (host, port) = provider.imap();
    let session = tokio::time::timeout(
        imap::TIMEOUT,
        imap::connect(
            host,
            port,
            true,
            imap::Login::XOAuth2 {
                user: &address,
                token: &tokens.access_token,
            },
        ),
    )
    .await
    .map_err(|_| Error::validation("the mail server didn't answer in time"))?
    .map_err(Error::validation)?;
    let mut session = session;
    let folder = imap::select(&mut session, "INBOX")
        .await
        .map_err(Error::validation)?;
    imap::logout(session).await;
    super::save_signed_in(
        db,
        key,
        super::SignedIn {
            household_id,
            user_id,
            provider: provider.as_str(),
            address: &address,
            refresh_token: &refresh,
            lookback_days,
            monitors: monitors.0,
            folder,
        },
    )
    .await?;
    Ok(address)
}

/// A fresh access token for a mailbox; saves a rotated refresh token.
pub async fn access_token(
    db: &PgPool,
    key: &ServerKey,
    mailbox_id: Uuid,
    provider: Provider,
    refresh_token: &str,
) -> Result<String> {
    let c = client(db, key, provider).await?;
    let tokens = token_request(
        &provider.token_url(&c.tenant),
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", &c.id),
            ("client_secret", &c.secret),
        ],
    )
    .await?;
    if let Some(new) = tokens.refresh_token.filter(|t| t != refresh_token) {
        sqlx::query("UPDATE mailboxes SET secret = $2 WHERE id = $1")
            .bind(mailbox_id)
            .bind(key.seal(new.as_bytes()))
            .execute(db)
            .await?;
    }
    Ok(tokens.access_token)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn google_authorize_url() {
        let url = authorize_url(
            Provider::Google,
            "cid",
            "common",
            "https://h.example/api/mailboxes/oauth/callback",
            "st",
            "ver",
        );
        let u = reqwest::Url::parse(&url).unwrap();
        let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
        assert_eq!(u.host_str(), Some("accounts.google.com"));
        assert_eq!(q["client_id"], "cid");
        assert_eq!(q["access_type"], "offline");
        assert_eq!(q["scope"], "https://mail.google.com/ openid email");
        assert_eq!(q["code_challenge"], challenge("ver"));
        assert_eq!(q["state"], "st");
    }

    #[test]
    fn microsoft_uses_tenant() {
        let url = authorize_url(
            Provider::Microsoft,
            "cid",
            "consumers",
            "https://x/cb",
            "s",
            "v",
        );
        assert!(
            url.starts_with("https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize?")
        );
        assert!(url.contains("IMAP.AccessAsUser.All"));
    }

    #[test]
    fn pkce_challenge_rfc7636() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn id_token_address() {
        let claims = B64URL.encode(br#"{"email":"Ann@Example.com","sub":"1"}"#);
        assert_eq!(
            address_in_id_token(&format!("h.{claims}.s")).as_deref(),
            Some("ann@example.com")
        );
        let ms = B64URL.encode(br#"{"preferred_username":"bob@outlook.com"}"#);
        assert_eq!(
            address_in_id_token(&format!("h.{ms}.s")).as_deref(),
            Some("bob@outlook.com")
        );
        assert_eq!(address_in_id_token("garbage"), None);
    }
}
