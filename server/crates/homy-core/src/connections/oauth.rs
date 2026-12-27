//! OAuth 2 sign-in (authorization code with PKCE) for connected accounts, the installation's
//! clients, and the provider addresses (tests point them at local stand-ins).

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{Error, Result, secret::ServerKey};
use sqlx::PgPool;

/// The client this server is registered as with a provider.
#[derive(Clone, Debug)]
pub struct OAuthApp {
    pub client_id: String,
    pub client_secret: String,
    /// Microsoft only: `common`, `consumers`, `organizations` or a tenant id.
    pub tenant: String,
    /// Send the client id and secret as HTTP Basic auth instead of in the form (Zoom).
    pub basic_auth: bool,
}

impl OAuthApp {
    /// A Microsoft sign-in address for this app's tenant (the defaults use `common`).
    pub fn tenanted(&self, url: &str) -> String {
        url.replace("/common/", &format!("/{}/", self.tenant))
    }
}

#[derive(Debug, Clone)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    /// Unix seconds.
    pub expires_at: i64,
    /// OpenID Connect: who signed in (asked with the `openid email` scopes).
    pub id_token: Option<String>,
}

/// The PKCE challenge of a verifier (S256).
pub fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

pub fn query(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={}", urlencoding(v)))
        .collect::<Vec<_>>()
        .join("&")
}

pub fn urlencoding(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<i64>,
    #[serde(default)]
    id_token: Option<String>,
}

async fn token(
    http: &reqwest::Client,
    url: &str,
    app: &OAuthApp,
    form: &[(&str, &str)],
) -> std::result::Result<Tokens, RemoteError> {
    homy_logs::outbound("oauth", "get a token", ask_token(http, url, app, form)).await
}

async fn ask_token(
    http: &reqwest::Client,
    url: &str,
    app: &OAuthApp,
    form: &[(&str, &str)],
) -> std::result::Result<Tokens, RemoteError> {
    let mut form = form.to_vec();
    let mut req = http.post(url).header(
        reqwest::header::CONTENT_TYPE,
        "application/x-www-form-urlencoded",
    );
    if app.basic_auth {
        req = req.basic_auth(&app.client_id, Some(&app.client_secret));
    } else {
        form.push(("client_id", &app.client_id));
        form.push(("client_secret", &app.client_secret));
    }
    let resp = req.body(query(&form)).send().await?;
    let status = resp.status();
    if status.as_u16() == 400 || status.as_u16() == 401 {
        return Err(RemoteError::Auth);
    }
    if !status.is_success() {
        return Err(RemoteError::Other(format!("sign-in failed ({status})")));
    }
    let t: TokenAnswer = resp
        .json()
        .await
        .map_err(|e| RemoteError::Other(format!("unexpected sign-in answer: {e}")))?;
    Ok(Tokens {
        access_token: t.access_token,
        refresh_token: t.refresh_token,
        expires_at: chrono::Utc::now().timestamp() + t.expires_in.unwrap_or(3600),
        id_token: t.id_token,
    })
}

pub async fn exchange(
    http: &reqwest::Client,
    url: &str,
    app: &OAuthApp,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> std::result::Result<Tokens, RemoteError> {
    exchange_for(http, url, app, code, redirect_uri, verifier, None).await
}

/// [`exchange`] for one resource's scopes (Microsoft gives a token per resource).
pub async fn exchange_for(
    http: &reqwest::Client,
    url: &str,
    app: &OAuthApp,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
    scope: Option<&str>,
) -> std::result::Result<Tokens, RemoteError> {
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect_uri),
        ("code_verifier", verifier),
    ];
    if let Some(s) = scope {
        form.push(("scope", s));
    }
    token(http, url, app, &form).await
}

pub async fn refresh(
    http: &reqwest::Client,
    url: &str,
    app: &OAuthApp,
    refresh_token: &str,
) -> std::result::Result<Tokens, RemoteError> {
    refresh_for(http, url, app, refresh_token, None).await
}

/// [`refresh`] for one resource's scopes.
pub async fn refresh_for(
    http: &reqwest::Client,
    url: &str,
    app: &OAuthApp,
    refresh_token: &str,
    scope: Option<&str>,
) -> std::result::Result<Tokens, RemoteError> {
    let mut form = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
    ];
    if let Some(s) = scope {
        form.push(("scope", s));
    }
    token(http, url, app, &form).await
}

/// The email address in an OpenID `id_token`. It came straight from the token endpoint over TLS,
/// so its signature isn't checked again.
pub fn id_token_email(id_token: &str) -> Option<String> {
    let payload = id_token.split('.').nth(1)?;
    let claims: serde_json::Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?)
            .ok()?;
    ["email", "preferred_username", "upn"]
        .iter()
        .filter_map(|k| claims[*k].as_str())
        .map(|s| s.trim().to_lowercase())
        .find(|s| s.contains('@'))
}

// ---------------------------------------------------------------- configuration

/// Provider addresses; tests point them at local stand-ins.
#[derive(Clone, Debug)]
pub struct Endpoints {
    pub google_auth: String,
    pub google_token: String,
    pub google_userinfo: String,
    pub google_calendar_list: String,
    pub google_caldav: String,
    /// Where Google CardDAV discovery starts.
    pub google_carddav: String,
    pub ms_auth: String,
    pub ms_token: String,
    pub graph: String,
    pub google_meet: String,
    pub zoom_auth: String,
    pub zoom_token: String,
    pub zoom_api: String,
    /// The IMAP server of signed-in accounts, `host:port`.
    pub google_imap: String,
    pub ms_imap: String,
    /// The SMTP server of signed-in accounts, `host:port` (465: TLS, otherwise STARTTLS).
    pub google_smtp: String,
    pub ms_smtp: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Endpoints {
            google_auth: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            google_token: "https://oauth2.googleapis.com/token".into(),
            google_userinfo: "https://openidconnect.googleapis.com/v1/userinfo".into(),
            google_calendar_list: "https://www.googleapis.com/calendar/v3/users/me/calendarList"
                .into(),
            google_caldav: "https://apidata.googleusercontent.com/caldav/v2".into(),
            google_carddav: "https://www.googleapis.com/.well-known/carddav".into(),
            ms_auth: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize".into(),
            ms_token: "https://login.microsoftonline.com/common/oauth2/v2.0/token".into(),
            graph: "https://graph.microsoft.com/v1.0".into(),
            google_meet: "https://meet.googleapis.com/v2/spaces".into(),
            zoom_auth: "https://zoom.us/oauth/authorize".into(),
            zoom_token: "https://zoom.us/oauth/token".into(),
            zoom_api: "https://api.zoom.us/v2".into(),
            google_imap: "imap.gmail.com:993".into(),
            ms_imap: "outlook.office365.com:993".into(),
            google_smtp: "smtp.gmail.com:465".into(),
            ms_smtp: "smtp.office365.com:587".into(),
        }
    }
}

/// What this server can connect to: Google and Microsoft need an OAuth client registered by the
/// admin (`HOMY_GOOGLE_CLIENT_ID`/`_SECRET`, `HOMY_MICROSOFT_CLIENT_ID`/`_SECRET`).
#[derive(Clone, Debug)]
pub struct Providers {
    pub http: reqwest::Client,
    pub google: Option<OAuthApp>,
    pub microsoft: Option<OAuthApp>,
    /// For Zoom meeting links (`HOMY_ZOOM_CLIENT_ID`/`_SECRET`).
    pub zoom: Option<OAuthApp>,
    pub endpoints: Endpoints,
}

impl Default for Providers {
    fn default() -> Self {
        Providers::from_env(|_| None)
    }
}

/// `host:port` as a server: TLS unless the host is this machine.
fn server(hp: &str) -> Option<(String, u16, bool)> {
    let (host, port) = hp.rsplit_once(':')?;
    let local = matches!(host, "localhost" | "127.0.0.1" | "::1");
    Some((host.to_string(), port.parse().ok()?, !local))
}

impl Providers {
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Self {
        let app = |id: &str, secret: &str| match (get(id), get(secret)) {
            (Some(client_id), Some(client_secret)) if !client_id.is_empty() => Some(OAuthApp {
                client_id,
                client_secret,
                tenant: "common".into(),
                basic_auth: false,
            }),
            _ => None,
        };
        let mut ep = Endpoints::default();
        for (var, field) in [
            ("HOMY_GOOGLE_AUTH_URL", &mut ep.google_auth),
            ("HOMY_GOOGLE_TOKEN_URL", &mut ep.google_token),
            ("HOMY_GOOGLE_USERINFO_URL", &mut ep.google_userinfo),
            (
                "HOMY_GOOGLE_CALENDAR_LIST_URL",
                &mut ep.google_calendar_list,
            ),
            ("HOMY_GOOGLE_CALDAV_URL", &mut ep.google_caldav),
            ("HOMY_GOOGLE_CARDDAV_URL", &mut ep.google_carddav),
            ("HOMY_MICROSOFT_AUTH_URL", &mut ep.ms_auth),
            ("HOMY_MICROSOFT_TOKEN_URL", &mut ep.ms_token),
            ("HOMY_MICROSOFT_GRAPH_URL", &mut ep.graph),
            ("HOMY_GOOGLE_MEET_URL", &mut ep.google_meet),
            ("HOMY_ZOOM_AUTH_URL", &mut ep.zoom_auth),
            ("HOMY_ZOOM_TOKEN_URL", &mut ep.zoom_token),
            ("HOMY_ZOOM_API_URL", &mut ep.zoom_api),
            ("HOMY_GOOGLE_IMAP", &mut ep.google_imap),
            ("HOMY_MICROSOFT_IMAP", &mut ep.ms_imap),
            ("HOMY_GOOGLE_SMTP", &mut ep.google_smtp),
            ("HOMY_MICROSOFT_SMTP", &mut ep.ms_smtp),
        ] {
            if let Some(v) = get(var).filter(|v| !v.is_empty()) {
                *field = v;
            }
        }
        Providers {
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(60))
                .redirect(reqwest::redirect::Policy::none())
                .user_agent("Homy")
                .build()
                .expect("http client"),
            google: app("HOMY_GOOGLE_CLIENT_ID", "HOMY_GOOGLE_CLIENT_SECRET"),
            microsoft: app("HOMY_MICROSOFT_CLIENT_ID", "HOMY_MICROSOFT_CLIENT_SECRET"),
            zoom: app("HOMY_ZOOM_CLIENT_ID", "HOMY_ZOOM_CLIENT_SECRET").map(|a| OAuthApp {
                basic_auth: true,
                ..a
            }),
            endpoints: ep,
        }
    }

    /// The IMAP server of a signed-in account: host, port, TLS (only plain to this machine).
    pub fn imap(&self, provider: &str) -> Option<(String, u16, bool)> {
        match provider {
            "google" => server(&self.endpoints.google_imap),
            "microsoft" => server(&self.endpoints.ms_imap),
            _ => None,
        }
    }

    /// The SMTP server of a signed-in account: host, port, TLS (only plain to this machine).
    pub fn smtp(&self, provider: &str) -> Option<(String, u16, bool)> {
        match provider {
            "google" => server(&self.endpoints.google_smtp),
            "microsoft" => server(&self.endpoints.ms_smtp),
            _ => None,
        }
    }

    /// Where tokens for `provider` come from.
    pub fn token_url(&self, provider: &str, app: &OAuthApp) -> String {
        match provider {
            "google" => self.endpoints.google_token.clone(),
            "zoom" => self.endpoints.zoom_token.clone(),
            _ => app.tenanted(&self.endpoints.ms_token),
        }
    }

    /// The OAuth client for `google` or `microsoft`: the server's environment, else the one an
    /// installation admin registered (Installation → Connected services).
    pub async fn oauth_app(
        &self,
        db: &PgPool,
        key: &ServerKey,
        provider: &str,
    ) -> Result<OAuthApp> {
        let env = match provider {
            "google" => self.google.as_ref(),
            "microsoft" => self.microsoft.as_ref(),
            "zoom" => {
                return self
                    .zoom
                    .clone()
                    .ok_or_else(|| Error::validation("Zoom isn't set up on this server"));
            }
            _ => return Err(Error::not_found("provider")),
        };
        if let Some(app) = env {
            return Ok(app.clone());
        }
        let row: Option<(String, Vec<u8>, String)> = sqlx::query_as(
            "SELECT client_id, client_secret, tenant FROM oauth_providers WHERE provider = $1",
        )
        .bind(provider)
        .fetch_optional(db)
        .await?;
        let (client_id, secret, tenant) = row
            .ok_or_else(|| Error::validation(format!("{provider} isn't set up on this server")))?;
        Ok(OAuthApp {
            client_id,
            client_secret: String::from_utf8(key.open(&secret)?).map_err(Error::internal)?,
            tenant,
            basic_auth: false,
        })
    }
}

// ---------------------------------------------------------------- types

#[derive(Debug, thiserror::Error)]
pub enum RemoteError {
    #[error("the provider refused the sign-in")]
    Auth,
    #[error("changed on the provider meanwhile")]
    Precondition,
    #[error("the provider doesn't allow this change")]
    Forbidden,
    #[error("{0}")]
    Other(String),
}

impl From<reqwest::Error> for RemoteError {
    fn from(e: reqwest::Error) -> Self {
        let what = if e.is_timeout() {
            "timed out"
        } else if e.is_connect() {
            "could not connect"
        } else {
            "request failed"
        };
        RemoteError::Other(format!("the provider {what}"))
    }
}

impl From<RemoteError> for Error {
    fn from(e: RemoteError) -> Self {
        match e {
            RemoteError::Precondition => Error::Conflict(e.to_string()),
            RemoteError::Forbidden => Error::Forbidden(e.to_string()),
            e => Error::validation(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_and_query() {
        // RFC 7636 appendix B.
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_eq!(query(&[("a", "x y"), ("b", "é/")]), "a=x%20y&b=%C3%A9%2F");
    }

    #[test]
    fn id_token_address() {
        let claims = URL_SAFE_NO_PAD.encode(br#"{"email":"Ann@Example.com","sub":"1"}"#);
        assert_eq!(
            id_token_email(&format!("h.{claims}.s")).as_deref(),
            Some("ann@example.com")
        );
        let ms = URL_SAFE_NO_PAD.encode(br#"{"preferred_username":"bob@outlook.com"}"#);
        assert_eq!(
            id_token_email(&format!("h.{ms}.s")).as_deref(),
            Some("bob@outlook.com")
        );
        assert_eq!(id_token_email("garbage"), None);
    }
}
