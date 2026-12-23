//! Google Calendar: OAuth sign-in, the calendar list over the REST API, and events over Google's
//! CalDAV endpoint (with the OAuth token), so they go through the same client as other CalDAV
//! servers.

use serde::Deserialize;

use super::oauth::{self, OAuthApp};
use super::{Endpoints, RemoteCalendar, RemoteError};

pub const SCOPES: &str = "openid email https://www.googleapis.com/auth/calendar \
                          https://www.googleapis.com/auth/meetings.space.created";

pub fn authorize_url(
    ep: &Endpoints,
    app: &OAuthApp,
    redirect_uri: &str,
    state: &str,
    challenge: &str,
) -> String {
    format!(
        "{}?{}",
        ep.google_auth,
        oauth::query(&[
            ("client_id", &app.client_id),
            ("redirect_uri", redirect_uri),
            ("response_type", "code"),
            ("scope", SCOPES),
            ("access_type", "offline"),
            ("prompt", "consent"),
            ("state", state),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
        ])
    )
}

async fn get_json<T: for<'de> Deserialize<'de>>(
    http: &reqwest::Client,
    url: &str,
    token: &str,
) -> Result<T, RemoteError> {
    let resp = http.get(url).bearer_auth(token).send().await?;
    let status = resp.status();
    if status.as_u16() == 401 {
        return Err(RemoteError::Auth);
    }
    if !status.is_success() {
        return Err(RemoteError::Other(format!("Google answered {status}")));
    }
    resp.json()
        .await
        .map_err(|e| RemoteError::Other(format!("unexpected answer from Google: {e}")))
}

#[derive(Deserialize)]
struct UserInfo {
    email: String,
}

pub async fn email(
    http: &reqwest::Client,
    ep: &Endpoints,
    token: &str,
) -> Result<String, RemoteError> {
    Ok(get_json::<UserInfo>(http, &ep.google_userinfo, token)
        .await?
        .email)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CalendarList {
    #[serde(default)]
    items: Vec<Item>,
    #[serde(default)]
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    summary_override: Option<String>,
    #[serde(default)]
    background_color: Option<String>,
    #[serde(default)]
    access_role: String,
}

/// The account's calendars; free/busy-only ones are left out.
pub async fn calendars(
    http: &reqwest::Client,
    ep: &Endpoints,
    token: &str,
) -> Result<Vec<RemoteCalendar>, RemoteError> {
    let mut out = Vec::new();
    let mut page: Option<String> = None;
    loop {
        let url = match &page {
            Some(p) => format!(
                "{}?pageToken={}",
                ep.google_calendar_list,
                oauth::urlencoding(p)
            ),
            None => ep.google_calendar_list.clone(),
        };
        let list: CalendarList = get_json(http, &url, token).await?;
        for i in list.items {
            if i.access_role == "freeBusyReader" {
                continue;
            }
            out.push(RemoteCalendar {
                name: i
                    .summary_override
                    .filter(|s| !s.is_empty())
                    .unwrap_or(i.summary),
                color: i.background_color,
                writable: matches!(i.access_role.as_str(), "owner" | "writer"),
                remote_id: i.id,
            });
        }
        match list.next_page_token {
            Some(p) => page = Some(p),
            None => break,
        }
    }
    Ok(out)
}

/// The CalDAV collection of a Google calendar.
pub fn collection(ep: &Endpoints, calendar_id: &str) -> String {
    format!(
        "{}/{}/events/",
        ep.google_caldav.trim_end_matches('/'),
        oauth::urlencoding(calendar_id)
    )
}
