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
    logs::issues::{self, IssueDetail, IssueQuery, LogIssue, UpdateIssue},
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
        .routes(routes!(household_issues))
        .routes(routes!(household_issue))
        .routes(routes!(instance_issues))
        .routes(routes!(fresh_issues))
        .routes(routes!(instance_issue, update_issue))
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

/// The errors of the household, grouped into issues, the latest first. Its owner only.
#[utoipa::path(get, path = "/logs/issues", tag = "logs", params(IssueQuery),
    responses((status = 200, body = Vec<LogIssue>), (status = 403)))]
async fn household_issues(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<IssueQuery>,
) -> Result<Json<Vec<LogIssue>>> {
    Ok(Json(issues::list(&s.db, &owner(&a)?, &q).await?))
}

#[utoipa::path(get, path = "/logs/issues/{id}", tag = "logs",
    responses((status = 200, body = IssueDetail), (status = 403), (status = 404)))]
async fn household_issue(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<IssueDetail>> {
    Ok(Json(issues::detail(&s.db, &owner(&a)?, id).await?))
}

/// The errors of the installation, grouped into issues, the latest first.
#[utoipa::path(get, path = "/instance/issues", tag = "logs", params(IssueQuery),
    responses((status = 200, body = Vec<LogIssue>), (status = 403)))]
async fn instance_issues(
    State(s): State<AppState>,
    a: AdminAuth,
    Query(q): Query<IssueQuery>,
) -> Result<Json<Vec<LogIssue>>> {
    in_app(a.0.session_id.is_some())?;
    Ok(Json(issues::list(&s.db, &Reader::Installation, &q).await?))
}

#[derive(serde::Serialize, utoipa::ToSchema)]
struct FreshIssues {
    /// Open issues that are new or came back in the last week.
    count: i64,
}

/// How many issues need a look, for the app's badge.
#[utoipa::path(get, path = "/instance/issues/fresh", tag = "logs",
    responses((status = 200, body = FreshIssues), (status = 403)))]
async fn fresh_issues(State(s): State<AppState>, a: AdminAuth) -> Result<Json<FreshIssues>> {
    in_app(a.0.session_id.is_some())?;
    let count = issues::fresh(&s.db).await?;
    Ok(Json(FreshIssues { count }))
}

#[utoipa::path(get, path = "/instance/issues/{id}", tag = "logs",
    responses((status = 200, body = IssueDetail), (status = 403), (status = 404)))]
async fn instance_issue(
    State(s): State<AppState>,
    a: AdminAuth,
    Path(id): Path<Uuid>,
) -> Result<Json<IssueDetail>> {
    in_app(a.0.session_id.is_some())?;
    Ok(Json(
        issues::detail(&s.db, &Reader::Installation, id).await?,
    ))
}

/// Set an issue's status, or leave a note.
#[utoipa::path(patch, path = "/instance/issues/{id}", tag = "logs", request_body = UpdateIssue,
    responses((status = 200, body = LogIssue), (status = 400), (status = 403), (status = 404)))]
async fn update_issue(
    State(s): State<AppState>,
    a: AdminAuth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateIssue>,
) -> Result<Json<LogIssue>> {
    in_app(a.0.session_id.is_some())?;
    Ok(Json(
        issues::update(&s.db, id, a.0.user_id, false, input).await?,
    ))
}

/// Tell the admins about new, returned and spiking issues, for as long as the server runs.
pub fn schedule_alerts(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            // Quietly: an alert that fails must not become the next issue.
            homy_logs::quietly(async {
                let url = state.public_url();
                let (apis, mail) = (&state.config.channels, state.config.mail.as_ref());
                if let Err(e) = issues::alert(&state.db, apis, mail, url.as_deref()).await {
                    tracing::warn!("alerts: {e}");
                }
            })
            .await;
        }
    })
}
