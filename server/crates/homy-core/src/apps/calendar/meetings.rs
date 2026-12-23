//! Meeting links for events: Jitsi Meet, Google Meet, Microsoft Teams and Zoom. The owner and
//! admins choose which are offered (Calendar settings); Meet, Teams and Zoom create the meeting
//! with the member's own account.

use super::providers::{self, Providers, RemoteError, zoom};
use crate::{
    Error, Result,
    app_settings::{self, AppSettings},
    apps::AppId,
    auth::AuthContext,
    secret::ServerKey,
};
use chrono::{DateTime, Utc};
use rand::{Rng, distributions::Alphanumeric};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

pub const PROVIDERS: &[&str] = &["jitsi", "google_meet", "teams", "zoom"];
pub const DEFAULT_JITSI: &str = "https://meet.jit.si";

/// Which meeting providers members may use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct MeetingSettings {
    pub jitsi: bool,
    /// The Jitsi server rooms are made on.
    pub jitsi_url: String,
    pub google_meet: bool,
    pub teams: bool,
    pub zoom: bool,
}

impl Default for MeetingSettings {
    fn default() -> Self {
        MeetingSettings {
            jitsi: true,
            jitsi_url: DEFAULT_JITSI.into(),
            google_meet: true,
            teams: true,
            zoom: true,
        }
    }
}

/// The Calendar app's household settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct CalendarSettings {
    pub meetings: MeetingSettings,
}

impl AppSettings for CalendarSettings {
    const APP: AppId = AppId::Calendar;

    fn validate(&self) -> Result<()> {
        let u = self.meetings.jitsi_url.trim();
        if !(u.starts_with("https://") || u.starts_with("http://"))
            || u.contains(char::is_whitespace)
            || u.len() > 500
        {
            return Err(Error::validation(
                "the Jitsi address must be an https:// address",
            ));
        }
        Ok(())
    }
}

pub async fn settings(db: &PgPool, household_id: Uuid) -> Result<CalendarSettings> {
    app_settings::household::<CalendarSettings>(db, household_id).await
}

/// Owner and admins only.
pub async fn set_settings(
    db: &PgPool,
    ctx: &AuthContext,
    s: CalendarSettings,
) -> Result<CalendarSettings> {
    ctx.require(crate::households::Role::Admin)?;
    let mut s = s;
    s.meetings.jitsi_url = s
        .meetings
        .jitsi_url
        .trim()
        .trim_end_matches('/')
        .to_string();
    app_settings::set_household(db, ctx.household_id, &s).await?;
    Ok(s)
}

/// A provider as the member sees it in the event editor.
#[derive(Debug, Serialize, ToSchema)]
pub struct MeetingOption {
    /// `jitsi`, `google_meet`, `teams` or `zoom`.
    pub provider: String,
    /// The member can create a link now.
    pub ready: bool,
    /// What's missing: `account` (connect one), `server` (not set up on this server).
    pub needs: Option<String>,
}

async fn has_account(db: &PgPool, ctx: &AuthContext, provider: &str) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM calendar_accounts
                        WHERE household_id = $1 AND user_id = $2 AND provider = $3)",
    )
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(provider)
    .fetch_one(db)
    .await?)
}

/// The providers that are on, and whether the member can use each.
pub async fn options(db: &PgPool, p: &Providers, ctx: &AuthContext) -> Result<Vec<MeetingOption>> {
    let s = settings(db, ctx.household_id).await?.meetings;
    let available = providers::availability(db, p).await?;
    let mut out = Vec::new();
    if s.jitsi {
        out.push(MeetingOption {
            provider: "jitsi".into(),
            ready: true,
            needs: None,
        });
    }
    for (on, provider, account, configured) in [
        (s.google_meet, "google_meet", "google", available.google),
        (s.teams, "teams", "microsoft", available.microsoft),
        (s.zoom, "zoom", "zoom", p.zoom.is_some()),
    ] {
        if !on {
            continue;
        }
        let has = has_account(db, ctx, account).await?;
        let needs = if has {
            None
        } else if configured {
            Some("account".to_string())
        } else {
            Some("server".to_string())
        };
        out.push(MeetingOption {
            provider: provider.into(),
            ready: has,
            needs,
        });
    }
    Ok(out)
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewMeeting {
    /// `jitsi`, `google_meet`, `teams` or `zoom`.
    pub provider: String,
    #[serde(default)]
    pub title: String,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MeetingLink {
    pub provider: String,
    pub url: String,
}

fn room() -> String {
    let id: String = rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(16)
        .map(char::from)
        .collect();
    format!("Homy-{id}")
}

fn remote(provider: &str, e: RemoteError) -> Error {
    match e {
        RemoteError::Auth => Error::validation(format!("sign in to {provider} again")),
        e => e.into(),
    }
}

async fn json_answer(resp: reqwest::Response, provider: &str) -> Result<serde_json::Value> {
    let status = resp.status();
    if status.as_u16() == 401 {
        return Err(Error::validation(format!("sign in to {provider} again")));
    }
    if status.as_u16() == 403 {
        return Err(Error::validation(match provider {
            "Microsoft" => "Teams meetings need a work or school account, signed in with Teams \
                            allowed: sign in to Microsoft again"
                .to_string(),
            _ => format!("sign in to {provider} again to allow meeting links"),
        }));
    }
    if !status.is_success() {
        return Err(Error::validation(format!("{provider} answered {status}")));
    }
    resp.json()
        .await
        .map_err(|e| Error::validation(format!("unexpected {provider} answer: {e}")))
}

/// A new Jitsi room on the household's Jitsi server, when Jitsi is on (the assistant's links).
pub async fn jitsi_link(db: &PgPool, household_id: Uuid) -> Result<String> {
    let s = settings(db, household_id).await?.meetings;
    if !s.jitsi {
        return Err(Error::validation("Jitsi meeting links are turned off"));
    }
    Ok(format!("{}/{}", s.jitsi_url.trim_end_matches('/'), room()))
}

/// Create a meeting link with a provider that is on.
pub async fn create(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    input: NewMeeting,
) -> Result<MeetingLink> {
    let s = settings(db, ctx.household_id).await?.meetings;
    let on = match input.provider.as_str() {
        "jitsi" => s.jitsi,
        "google_meet" => s.google_meet,
        "teams" => s.teams,
        "zoom" => s.zoom,
        _ => return Err(Error::validation("unknown meeting provider")),
    };
    if !on {
        return Err(Error::validation("this meeting provider is turned off"));
    }
    let starts = input.starts_at.unwrap_or_else(Utc::now);
    let ends = input
        .ends_at
        .filter(|e| *e > starts)
        .unwrap_or(starts + chrono::Duration::hours(1));
    let title = if input.title.trim().is_empty() {
        "Meeting".to_string()
    } else {
        input.title.trim().to_string()
    };
    let token = |account: &'static str, name: &'static str| async move {
        providers::member_token(db, p, key, ctx, account)
            .await?
            .ok_or_else(|| Error::validation(format!("connect a {name} account first")))
    };
    let url = match input.provider.as_str() {
        "jitsi" => format!("{}/{}", s.jitsi_url.trim_end_matches('/'), room()),
        "google_meet" => {
            let t = token("google", "Google").await?;
            let v = json_answer(
                p.http
                    .post(&p.endpoints.google_meet)
                    .bearer_auth(t)
                    .json(&json!({}))
                    .send()
                    .await
                    .map_err(|e| remote("Google", e.into()))?,
                "Google",
            )
            .await?;
            v["meetingUri"]
                .as_str()
                .ok_or_else(|| Error::validation("Google didn't give a link"))?
                .to_string()
        }
        "teams" => {
            let t = token("microsoft", "Microsoft").await?;
            let v = json_answer(
                p.http
                    .post(format!("{}/me/onlineMeetings", p.endpoints.graph))
                    .bearer_auth(t)
                    .json(&json!({
                        "subject": title,
                        "startDateTime": starts.to_rfc3339(),
                        "endDateTime": ends.to_rfc3339(),
                    }))
                    .send()
                    .await
                    .map_err(|e| remote("Microsoft", e.into()))?,
                "Microsoft",
            )
            .await?;
            v["joinWebUrl"]
                .as_str()
                .ok_or_else(|| Error::validation("Microsoft didn't give a link"))?
                .to_string()
        }
        _ => {
            let t = token("zoom", "Zoom").await?;
            zoom::create_meeting(
                &p.http,
                &p.endpoints,
                &t,
                &title,
                starts,
                (ends - starts).num_minutes(),
            )
            .await
            .map_err(|e| remote("Zoom", e))?
        }
    };
    Ok(MeetingLink {
        provider: input.provider,
        url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jitsi_rooms_are_unique() {
        let (a, b) = (room(), room());
        assert_ne!(a, b);
        assert!(a.starts_with("Homy-") && a.len() == 21);
    }

    #[test]
    fn settings_check_the_jitsi_address() {
        let mut s = CalendarSettings::default();
        assert!(s.validate().is_ok());
        s.meetings.jitsi_url = "meet example".into();
        assert!(s.validate().is_err());
    }
}
