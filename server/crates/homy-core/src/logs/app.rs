//! Errors of the app itself, sent by it.

use crate::apps::AppId;
use crate::error::{Error, Result};
use homy_logs::{Ctx, Data, Entry, Level, Logs};
use regex::Regex;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use utoipa::ToSchema;
use uuid::Uuid;

/// Errors in one request, and of one member in a minute, at most.
pub const MAX_ERRORS: usize = 20;
const PER_MINUTE: usize = 60;
const MAX_FRAMES: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AppErrorKind {
    /// A page that fails while showing.
    Crash,
    /// An error nothing in the app caught.
    Error,
    /// A promise nothing in the app caught.
    Rejection,
    /// An error thrown while making a request or reading its answer.
    Request,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AppError {
    pub kind: AppErrorKind,
    pub message: String,
    /// The error's name, such as `TypeError`.
    pub name: Option<String>,
    /// Where in the built code, one frame each, without the server's address.
    #[serde(default)]
    pub stack: Vec<String>,
    /// The pattern of the screen (`/documents/$id`), never the address.
    pub screen: Option<String>,
    /// The app it happened in (`documents`).
    pub app: Option<String>,
    /// What the app did just before, oldest first.
    #[serde(default)]
    pub traces: Vec<Uuid>,
    /// How often it happened in a row.
    #[serde(default)]
    pub times: Option<i32>,
    /// Seconds since it happened: it may have waited for the server.
    #[serde(default)]
    pub ago: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AppErrors {
    /// The app's version.
    pub version: String,
    /// `web`, `desktop`, `ios` or `android`.
    pub platform: Option<String>,
    pub errors: Vec<AppError>,
}

static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""[^"]*"?"#).expect("a pattern"));
static SCREEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^/[A-Za-z0-9/_$.{}*-]{0,199}$").expect("a pattern"));
static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._+-]{0,39}$").expect("a pattern"));

fn cut(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// A screen's pattern. Anything with an id in it is an address, not a pattern.
pub(super) fn screen(s: Option<&str>) -> Option<String> {
    s.filter(|s| SCREEN.is_match(s) && !s.split('/').any(|p| Uuid::parse_str(p).is_ok()))
        .map(String::from)
}

/// A version, a platform or an error's name.
pub(super) fn word(s: Option<&str>) -> Option<String> {
    s.filter(|s| WORD.is_match(s)).map(String::from)
}

pub(super) fn version(s: &str) -> Result<String> {
    word(Some(s)).ok_or_else(|| Error::validation("version is missing or not a version"))
}

/// At most so many errors of one member in a minute: a broken page must not fill the logs.
fn allowed(user: Uuid, n: usize) -> bool {
    static SEEN: LazyLock<Mutex<HashMap<Uuid, (Instant, usize)>>> = LazyLock::new(Default::default);
    const MINUTE: Duration = Duration::from_secs(60);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    seen.retain(|_, (t, _)| t.elapsed() < MINUTE);
    let (_, used) = seen.entry(user).or_insert((Instant::now(), 0));
    *used += n;
    *used <= PER_MINUTE
}

/// Keep the errors as the member's, in the household they are signed in to.
pub async fn keep(logs: &Logs, user: Uuid, household: Option<Uuid>, sent: AppErrors) -> Result<()> {
    if sent.errors.len() > MAX_ERRORS {
        return Err(Error::validation("at most 20 errors at once"));
    }
    let version = version(&sent.version)?;
    if !allowed(user, sent.errors.len()) {
        return Err(Error::TooMany("too many errors at once".into()));
    }
    let platform = word(sent.platform.as_deref());
    for e in sent.errors {
        let (event, code) = match e.kind {
            AppErrorKind::Crash => ("app.crash", "crash"),
            AppErrorKind::Error => ("app.error", "error"),
            AppErrorKind::Rejection => ("app.rejection", "rejection"),
            AppErrorKind::Request => ("app.request", "request"),
        };
        // What is between quotes may be what a member typed or keeps.
        let message = QUOTED.replace_all(&e.message, "\"…\"");
        let name = word(e.name.as_deref()).unwrap_or_else(|| code.into());
        let stack: Vec<String> = e
            .stack
            .iter()
            .take(MAX_FRAMES)
            .map(|f| cut(f, 300))
            .collect();
        let traces: Vec<String> = e.traces.iter().take(10).map(Uuid::to_string).collect();
        let data = Data {
            source: Some("app"),
            user_id: Some(user),
            household_id: household,
            app: e
                .app
                .and_then(|a| a.parse::<AppId>().ok())
                .map(AppId::as_str),
            route: screen(e.screen.as_deref()),
            ..Data::default()
        };
        homy_logs::scope(Ctx::new(logs, data), async {
            Entry::new(Level::Error, event, cut(&message, 500))
                .code(name)
                .version(version.as_str())
                .with("platform", platform.clone())
                .with("stack", stack)
                .with("traces_before", traces)
                .with("times", e.times.unwrap_or(1).clamp(1, 10_000))
                .with("seconds_ago", e.ago.unwrap_or(0).max(0))
                .record();
        })
        .await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_is_a_pattern() {
        assert_eq!(
            screen(Some("/documents/$id")).as_deref(),
            Some("/documents/$id")
        );
        assert_eq!(screen(Some("https://h/x?token=1")), None);
        assert_eq!(screen(Some("/s/a b")), None);
        assert_eq!(
            screen(Some("/files/0198c1de-5a0b-7c11-8f00-1234567890ab")),
            None
        );
    }

    #[test]
    fn a_broken_page_is_held_back() {
        let user = Uuid::now_v7();
        assert!(allowed(user, 60));
        assert!(!allowed(user, 1));
        assert!(allowed(Uuid::now_v7(), 1));
    }
}
