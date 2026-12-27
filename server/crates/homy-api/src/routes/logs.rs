//! The logs: all of them for the installation's admins, a household's for its owner.

use crate::{
    extract::{AdminAuth, Auth},
    state::AppState,
};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use homy_core::{
    Error, Result,
    auth::AuthVia,
    logs::{self, LogEntry, LogPage, LogQuery, Reader},
};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(household_logs))
        .routes(routes!(household_log_trace))
        .routes(routes!(instance_logs))
        .routes(routes!(instance_log_trace))
}

/// Logs are read signed in to the app: an API token made for something else doesn't open them.
fn in_app(session: bool) -> Result<()> {
    if session {
        Ok(())
    } else {
        Err(Error::Forbidden("API tokens cannot read logs".into()))
    }
}

fn owner(a: &Auth) -> Result<Reader> {
    in_app(matches!(a.via, AuthVia::Session(_)))?;
    Reader::owner(a)
}

/// What happened in the household, newest first. Its owner only; what happens in spaces they
/// don't see is left out.
#[utoipa::path(get, path = "/logs", tag = "logs", params(LogQuery),
    responses((status = 200, body = LogPage), (status = 403)))]
async fn household_logs(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<LogQuery>,
) -> Result<Json<LogPage>> {
    Ok(Json(logs::search(&s.db, &owner(&a)?, &q).await?))
}

/// Everything one action caused, in order.
#[utoipa::path(get, path = "/logs/traces/{id}", tag = "logs",
    responses((status = 200, body = Vec<LogEntry>), (status = 403)))]
async fn household_log_trace(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<LogEntry>>> {
    Ok(Json(logs::trace(&s.db, &owner(&a)?, id).await?))
}

/// What happened on the installation, newest first.
#[utoipa::path(get, path = "/instance/logs", tag = "logs", params(LogQuery),
    responses((status = 200, body = LogPage), (status = 403)))]
async fn instance_logs(
    State(s): State<AppState>,
    a: AdminAuth,
    Query(q): Query<LogQuery>,
) -> Result<Json<LogPage>> {
    in_app(a.0.session_id.is_some())?;
    Ok(Json(logs::search(&s.db, &Reader::Installation, &q).await?))
}

/// Everything one action caused, in order.
#[utoipa::path(get, path = "/instance/logs/traces/{id}", tag = "logs",
    responses((status = 200, body = Vec<LogEntry>), (status = 403)))]
async fn instance_log_trace(
    State(s): State<AppState>,
    a: AdminAuth,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<LogEntry>>> {
    in_app(a.0.session_id.is_some())?;
    Ok(Json(logs::trace(&s.db, &Reader::Installation, id).await?))
}
