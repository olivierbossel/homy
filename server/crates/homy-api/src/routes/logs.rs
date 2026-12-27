//! The logs: all of them for the installation's admins, a household's for its owner.

use crate::{
    extract::{AdminAuth, Auth, SignedIn},
    state::AppState,
};
use axum::{
    Json,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::StatusCode,
};
use homy_core::{
    Error, Result,
    auth::AuthVia,
    logs::app::{self, AppErrors},
    logs::issues::{self, IssueDetail, IssueQuery, LogIssue, UpdateIssue},
    logs::reports::{self, HandleReport, NewReport, ProblemReport, ReportDetail, ReportQuery},
    logs::{self, LogEntry, LogPage, LogQuery, Reader},
};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// No request here needs more: errors of the app, a report, a note.
const MAX_BODY: usize = 64 * 1024;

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
        .routes(routes!(app_errors))
        .routes(routes!(report_problem, household_reports))
        .routes(routes!(household_report))
        .routes(routes!(instance_reports))
        .routes(routes!(instance_report, handle_report))
        .layer(DefaultBodyLimit::max(MAX_BODY))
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

/// Errors of the app itself, for the logs. Whose they are comes from the session.
#[utoipa::path(post, path = "/logs/app", tag = "logs", request_body = AppErrors,
    responses((status = 204), (status = 400), (status = 413), (status = 429)))]
async fn app_errors(
    State(s): State<AppState>,
    a: SignedIn,
    Json(sent): Json<AppErrors>,
) -> Result<StatusCode> {
    if a.session_id.is_none() {
        return Err(Error::Forbidden("only the app sends its errors".into()));
    }
    let household = a.context(&s.db).await?.map(|c| c.household_id);
    app::keep(&s.logs, a.user_id, household, sent).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Serialize, utoipa::ToSchema)]
struct ReportMade {
    id: Uuid,
}

/// Report a problem in one's own words, for the household's owner and the installation's admins.
#[utoipa::path(post, path = "/logs/reports", tag = "logs", request_body = NewReport,
    responses((status = 201, body = ReportMade), (status = 400), (status = 429)))]
async fn report_problem(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewReport>,
) -> Result<(StatusCode, Json<ReportMade>)> {
    if !matches!(a.via, AuthVia::Session(_)) {
        return Err(Error::Forbidden("problems are reported in the app".into()));
    }
    let id = reports::create(&s.db, &a, input).await?;
    Ok((StatusCode::CREATED, Json(ReportMade { id })))
}

/// What members of the household reported, the latest first. Its owner only.
#[utoipa::path(get, path = "/logs/reports", tag = "logs", params(ReportQuery),
    responses((status = 200, body = Vec<ProblemReport>), (status = 403)))]
async fn household_reports(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<ReportQuery>,
) -> Result<Json<Vec<ProblemReport>>> {
    Ok(Json(reports::list(&s.db, &owner(&a)?, &q).await?))
}

#[utoipa::path(get, path = "/logs/reports/{id}", tag = "logs",
    responses((status = 200, body = ReportDetail), (status = 403), (status = 404)))]
async fn household_report(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<ReportDetail>> {
    Ok(Json(reports::detail(&s.db, &owner(&a)?, id).await?))
}

/// What members of the installation reported, the latest first.
#[utoipa::path(get, path = "/instance/reports", tag = "logs", params(ReportQuery),
    responses((status = 200, body = Vec<ProblemReport>), (status = 403)))]
async fn instance_reports(
    State(s): State<AppState>,
    a: AdminAuth,
    Query(q): Query<ReportQuery>,
) -> Result<Json<Vec<ProblemReport>>> {
    in_app(a.0.session_id.is_some())?;
    Ok(Json(reports::list(&s.db, &Reader::Installation, &q).await?))
}

#[utoipa::path(get, path = "/instance/reports/{id}", tag = "logs",
    responses((status = 200, body = ReportDetail), (status = 403), (status = 404)))]
async fn instance_report(
    State(s): State<AppState>,
    a: AdminAuth,
    Path(id): Path<Uuid>,
) -> Result<Json<ReportDetail>> {
    in_app(a.0.session_id.is_some())?;
    Ok(Json(
        reports::detail(&s.db, &Reader::Installation, id).await?,
    ))
}

/// Mark a report as handled, or not.
#[utoipa::path(patch, path = "/instance/reports/{id}", tag = "logs", request_body = HandleReport,
    responses((status = 204), (status = 403), (status = 404)))]
async fn handle_report(
    State(s): State<AppState>,
    a: AdminAuth,
    Path(id): Path<Uuid>,
    Json(input): Json<HandleReport>,
) -> Result<StatusCode> {
    in_app(a.0.session_id.is_some())?;
    reports::handle(&s.db, id, input.handled).await?;
    Ok(StatusCode::NO_CONTENT)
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
