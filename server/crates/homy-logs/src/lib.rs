//! What happens in Homy, kept in the database so that people and AI agents can look back at it.
//!
//! - [`Ctx`] says whose action code runs for (its trace, household, member, app…). It follows the
//!   task: [`scope`] sets it, [`spawn`] carries it to a detached task, jobs restore it.
//! - [`Entry::record`] keeps an entry; [`Capture`] keeps the `tracing` events of Homy's own code
//!   and the warnings of its libraries.
//! - [`Logs`] writes them in batches, in the background: recording never waits and never fails.
//!
//! Never log what households keep in Homy: titles, names of files, amounts, text of mails, or
//! what a member typed. Ids, codes, counts and durations say enough. [`redact`] is a safety net.

mod capture;
mod ctx;
mod issues;
mod redact;
mod store;

pub use capture::Capture;
pub use ctx::{
    Ctx, Data, blocking_scope, current, new_trace, quietly, scope, set, spawn, subtrace,
};
pub use issues::returned;
pub use redact::redact;
pub use store::{Logs, Settings, ensure_days, forget_household, keep_within, settings};

use chrono::{DateTime, Utc};
use serde_json::{Map, Value};
use std::fmt::Display;
use std::future::Future;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use uuid::Uuid;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The commit this server was built from (`HOMY_COMMIT` at build time), `dev` when unknown.
pub const COMMIT: &str = match option_env!("HOMY_COMMIT") {
    Some(c) => c,
    None => "dev",
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i16)]
pub enum Level {
    /// Kept only while full detail is on.
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Debug => "debug",
            Level::Info => "info",
            Level::Warn => "warn",
            Level::Error => "error",
        }
    }
    pub fn of(n: i16) -> Self {
        match n {
            i16::MIN..=1 => Level::Debug,
            2 => Level::Info,
            3 => Level::Warn,
            _ => Level::Error,
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [Level::Debug, Level::Info, Level::Warn, Level::Error]
            .into_iter()
            .find(|l| l.as_str() == s)
    }
}

/// Something that happened. Whose action it belongs to comes from the current [`Ctx`].
#[derive(Debug, Clone)]
#[must_use = "an entry is kept once recorded"]
pub struct Entry {
    pub(crate) id: Uuid,
    pub(crate) at: DateTime<Utc>,
    pub(crate) level: Level,
    pub(crate) event: String,
    pub(crate) message: String,
    pub(crate) code: Option<String>,
    pub(crate) status: Option<i16>,
    pub(crate) duration_ms: Option<i64>,
    pub(crate) version: Option<String>,
    pub(crate) details: Map<String, Value>,
    pub(crate) ctx: Data,
}

/// Longest message and longest text in the details, in characters.
const MAX_TEXT: usize = 2_000;

impl Entry {
    /// `event` is a stable dotted name to search for (`job.failed`); `message` says it in words.
    pub fn new(level: Level, event: impl Into<String>, message: impl Display) -> Self {
        Self {
            id: Uuid::now_v7(),
            at: Utc::now(),
            level,
            event: event.into(),
            message: redact(&message.to_string(), MAX_TEXT),
            code: None,
            status: None,
            duration_ms: None,
            version: None,
            details: Map::new(),
            ctx: Data::default(),
        }
    }

    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    pub fn status(mut self, status: u16) -> Self {
        self.status = Some(status as i16);
        self
    }

    pub fn took(mut self, time: Duration) -> Self {
        self.duration_ms = Some(time.as_millis() as i64);
        self
    }

    /// The version it happened in, when that isn't this server's (the app's).
    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    /// Text is redacted; prefer ids, counts and codes.
    pub fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.details.insert(key.into(), clean(value.into()));
        self
    }

    /// Keep it, for the action that runs now.
    pub fn record(self) {
        let ctx = current();
        // Problems show on the console too; `Capture` leaves this target alone.
        let details = Value::Object(self.details.clone());
        match self.level {
            Level::Error => {
                tracing::error!(target: ECHO, event = %self.event, %details, "{}", self.message)
            }
            Level::Warn => {
                tracing::warn!(target: ECHO, event = %self.event, %details, "{}", self.message)
            }
            _ => {
                tracing::debug!(target: ECHO, event = %self.event, "{}", self.message)
            }
        }
        self.keep(ctx);
    }

    pub(crate) fn keep(mut self, ctx: Option<Ctx>) {
        let logs = match &ctx {
            Some(c) => {
                self.ctx = c.data();
                c.logs().clone()
            }
            None => match GLOBAL.get() {
                Some(l) => l.clone(),
                None => return,
            },
        };
        logs.push(self);
    }
}

/// The `tracing` target of entries already kept by [`Entry::record`].
pub(crate) const ECHO: &str = "homy_logs::echo";

fn clean(v: Value) -> Value {
    match v {
        Value::String(s) => Value::String(redact(&s, MAX_TEXT)),
        Value::Array(a) => Value::Array(a.into_iter().map(clean).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, clean(v))).collect()),
        v => v,
    }
}

static GLOBAL: OnceLock<Logs> = OnceLock::new();

/// Where entries go when they belong to no action (the server's start, its schedulers).
pub fn set_global(logs: &Logs) {
    let _ = GLOBAL.set(logs.clone());
}

/// Entries for panics, with where they happened. The usual report still goes to the console.
pub fn catch_panics() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let what = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".into());
        let at = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()));
        Entry::new(Level::Error, "panic", what)
            .code("panic")
            .with("at", at)
            .keep(current());
        usual(info);
    }));
}

/// Run a call to a service outside Homy and keep how it went: which service (`claude`,
/// `telegram`, `imap`…), what for, how long it took and the error when it failed.
pub async fn outbound<T, E: Display>(
    service: &str,
    operation: &str,
    call: impl Future<Output = Result<T, E>>,
) -> Result<T, E> {
    let start = Instant::now();
    let r = call.await;
    let e = match &r {
        Ok(_) => Entry::new(
            Level::Info,
            "service.call",
            format!("{service}: {operation}"),
        ),
        Err(e) => Entry::new(
            Level::Warn,
            "service.failed",
            format!("{service}: {operation} failed: {e}"),
        )
        .code("service"),
    };
    e.took(start.elapsed())
        .with("service", service)
        .with("operation", operation)
        .record();
    r
}
