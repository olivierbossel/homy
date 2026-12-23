//! Zoom: OAuth sign-in and meeting links (no calendars).

use super::{Endpoints, RemoteError, oauth};
use chrono::{DateTime, Utc};
use oauth::OAuthApp;
use serde_json::{Value, json};

pub fn authorize_url(
    ep: &Endpoints,
    app: &OAuthApp,
    redirect_uri: &str,
    state: &str,
    challenge: &str,
) -> String {
    format!(
        "{}?{}",
        ep.zoom_auth,
        oauth::query(&[
            ("client_id", &app.client_id),
            ("redirect_uri", redirect_uri),
            ("response_type", "code"),
            ("state", state),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
        ])
    )
}

async fn json_of(resp: reqwest::Response) -> Result<Value, RemoteError> {
    let status = resp.status();
    if status.as_u16() == 401 {
        return Err(RemoteError::Auth);
    }
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(RemoteError::Other(format!(
            "Zoom answered {status}: {}",
            body.chars().take(200).collect::<String>()
        )));
    }
    resp.json()
        .await
        .map_err(|e| RemoteError::Other(format!("unexpected Zoom answer: {e}")))
}

/// The signed-in Zoom user's email.
pub async fn email(
    http: &reqwest::Client,
    ep: &Endpoints,
    token: &str,
) -> Result<String, RemoteError> {
    let v = json_of(
        http.get(format!("{}/users/me", ep.zoom_api))
            .bearer_auth(token)
            .send()
            .await?,
    )
    .await?;
    v["email"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| RemoteError::Other("Zoom didn't give an email".into()))
}

/// A scheduled Zoom meeting; returns its join link.
pub async fn create_meeting(
    http: &reqwest::Client,
    ep: &Endpoints,
    token: &str,
    topic: &str,
    starts_at: DateTime<Utc>,
    minutes: i64,
) -> Result<String, RemoteError> {
    let v = json_of(
        http.post(format!("{}/users/me/meetings", ep.zoom_api))
            .bearer_auth(token)
            .json(&json!({
                "topic": topic,
                "type": 2,
                "start_time": starts_at.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
                "duration": minutes.clamp(15, 24 * 60),
                "timezone": "UTC",
            }))
            .send()
            .await?,
    )
    .await?;
    v["join_url"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| RemoteError::Other("Zoom didn't give a link".into()))
}
