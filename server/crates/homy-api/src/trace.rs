//! Each request is an action with its trace, and most are kept in the logs.

use crate::state::AppState;
use axum::{
    body::Body,
    extract::{MatchedPath, Request, State},
    http::{HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use homy_core::error::ErrorCode;
use homy_logs::{Ctx, Data, Entry, Level};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The answer's trace: quote it to find in the logs what a request did.
pub const HEADER: &str = "x-trace-id";
/// Requests that take longer are kept even when they only read.
const SLOW: Duration = Duration::from_secs(2);

/// Changes under way, and when the last one ended.
static CHANGES: Mutex<(u32, Option<Instant>)> = Mutex::new((0, None));

fn changes() -> MutexGuard<'static, (u32, Option<Instant>)> {
    CHANGES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A change under way: counted until it is dropped, also when the visitor hangs up.
struct Change;

impl Change {
    fn begin() -> Change {
        changes().0 += 1;
        Change
    }
}

impl Drop for Change {
    fn drop(&mut self) {
        let mut c = changes();
        c.0 -= 1;
        c.1 = Some(Instant::now());
    }
}

/// Seconds since someone last changed something: 0 during a change, `None` when nobody did since the
/// server started.
pub fn quiet_for() -> Option<u64> {
    match *changes() {
        (0, last) => last.map(|t| t.elapsed().as_secs()),
        _ => Some(0),
    }
}

fn reads(method: &Method) -> bool {
    matches!(
        method.as_str(),
        "GET" | "HEAD" | "OPTIONS" | "PROPFIND" | "REPORT"
    )
}

pub async fn trace(State(s): State<AppState>, req: Request, next: Next) -> Response {
    let method = req.method().clone();
    // Never the path itself: share links and calendar feeds carry their secret there.
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map(|p| format!("{method} {}", p.as_str()));
    let ctx = Ctx::new(
        &s.logs,
        Data {
            source: Some("server"),
            route: route.clone(),
            ..Data::default()
        },
    );
    let id = ctx.data().trace_id;
    let start = Instant::now();
    let _change = (!reads(&method)).then(Change::begin);
    let mut res = homy_logs::scope(ctx.clone(), next.run(req)).await;
    let took = start.elapsed();
    if let Some(v) = id.and_then(|id| HeaderValue::from_str(&id.to_string()).ok()) {
        res.headers_mut().insert(HEADER, v);
    }
    if let Some(route) = route {
        let code = res.extensions().get::<ErrorCode>().map(|c| c.0);
        if let Some(e) = entry(&method, &route, res.status(), code, took) {
            homy_logs::scope(ctx, async { e.record() }).await;
        }
    }
    res
}

/// How a request is kept. Reads that went well only count while full detail is on.
fn entry(
    method: &Method,
    route: &str,
    status: StatusCode,
    code: Option<&'static str>,
    took: Duration,
) -> Option<Entry> {
    // Parts of a big upload: its start and end are enough.
    let part = method == Method::PATCH && route.ends_with("/uploads/{id}");
    if method == Method::OPTIONS {
        return None;
    }
    // The cause of a 500 is an error of its own, in the same trace.
    let level = if status.is_server_error() {
        Level::Warn
    } else if status.is_client_error() || took > SLOW || !(reads(method) || part) {
        Level::Info
    } else {
        Level::Debug
    };
    let failed = status.is_client_error() || status.is_server_error();
    let mut e = Entry::new(
        level,
        if failed { "request.failed" } else { "request" },
        format!("{route} → {}", status.as_u16()),
    )
    .status(status.as_u16())
    .took(took);
    if failed {
        e = e.code(code.unwrap_or("http"));
    }
    if took > SLOW {
        e = e.with("slow", true);
    }
    Some(e)
}

/// The answer to a request whose handler panicked; the panic itself is in the logs.
pub fn panicked(_: Box<dyn std::any::Any + Send + 'static>) -> Response<Body> {
    homy_core::error::internal_answer().into_response()
}
