//! OAuth 2 sign-in (authorization code with PKCE) for Google and Microsoft calendars.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::RemoteError;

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
}

async fn token(
    http: &reqwest::Client,
    url: &str,
    app: &OAuthApp,
    form: &[(&str, &str)],
) -> Result<Tokens, RemoteError> {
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
    })
}

pub async fn exchange(
    http: &reqwest::Client,
    url: &str,
    app: &OAuthApp,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> Result<Tokens, RemoteError> {
    token(
        http,
        url,
        app,
        &[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", verifier),
        ],
    )
    .await
}

pub async fn refresh(
    http: &reqwest::Client,
    url: &str,
    app: &OAuthApp,
    refresh_token: &str,
) -> Result<Tokens, RemoteError> {
    token(
        http,
        url,
        app,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
        ],
    )
    .await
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
}
