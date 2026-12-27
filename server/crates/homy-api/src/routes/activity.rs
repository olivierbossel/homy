//! The household's background jobs: followed by its members (not guests), controlled by the owner
//! and admins.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use homy_core::{
    Result,
    activity::{self, Activity, ActivityBadge, JobGroupInput, JobItem, JobQuery},
    households::Role,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_activity))
        .routes(routes!(list_activity_jobs))
        .routes(routes!(retry_job))
        .routes(routes!(pause_job))
        .routes(routes!(resume_job))
        .routes(routes!(cancel_job))
        .routes(routes!(dismiss_job))
        .routes(routes!(dismiss_failed_jobs))
        .routes(routes!(pause_jobs))
        .routes(routes!(update_job_group))
        .routes(routes!(activity_badge))
        .layer(tower_http::add_extension::AddExtensionLayer::new(
            crate::extract::NoGuests,
        ))
}

async fn summary(s: &AppState, a: &Auth) -> Result<Json<Activity>> {
    let manager = a.role >= Role::Admin;
    Ok(Json(
        activity::summary(&s.db, &s.models, a.household_id, manager).await?,
    ))
}

/// What the household's background jobs are doing.
#[utoipa::path(get, path = "/activity", tag = "activity",
    responses((status = 200, body = Activity)))]
async fn get_activity(State(s): State<AppState>, a: Auth) -> Result<Json<Activity>> {
    summary(&s, &a).await
}

/// Jobs running and waiting, failures (owner and admins), or the last 7 days.
#[utoipa::path(get, path = "/activity/jobs", tag = "activity", params(JobQuery),
    responses((status = 200, body = Vec<JobItem>)))]
async fn list_activity_jobs(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<JobQuery>,
) -> Result<Json<Vec<JobItem>>> {
    let manager = a.role >= Role::Admin;
    Ok(Json(
        activity::list(&s.db, a.household_id, a.user_id, manager, &q).await?,
    ))
}

/// Run a failed or stopped job again from its first attempt (owner and admins).
#[utoipa::path(post, path = "/activity/jobs/{id}/retry", tag = "activity",
    responses((status = 204)))]
async fn retry_job(State(s): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> Result<StatusCode> {
    a.require(Role::Admin)?;
    activity::retry(&s.db, a.household_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Hold a job (owner and admins). A running one that works through many items stops after the one
/// at hand; another running one answers 409.
#[utoipa::path(post, path = "/activity/jobs/{id}/pause", tag = "activity",
    responses((status = 204), (status = 409)))]
async fn pause_job(State(s): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> Result<StatusCode> {
    a.require(Role::Admin)?;
    activity::pause_job(&s.db, a.household_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Let a paused job go on where it was (owner and admins).
#[utoipa::path(post, path = "/activity/jobs/{id}/resume", tag = "activity",
    responses((status = 204), (status = 409)))]
async fn resume_job(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    a.require(Role::Admin)?;
    activity::resume_job(&s.db, a.household_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Stop a job for good (owner and admins); a running one stops within seconds. Jobs that would
/// leave things half done answer 409.
#[utoipa::path(post, path = "/activity/jobs/{id}/cancel", tag = "activity",
    responses((status = 204), (status = 409)))]
async fn cancel_job(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    a.require(Role::Admin)?;
    activity::cancel_job(&s.db, &s.storage, a.household_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// How many failures were dismissed.
#[derive(Debug, Serialize, ToSchema)]
pub struct Dismissed {
    pub dismissed: u64,
}

/// Hide a failure from the list and the badge.
#[utoipa::path(post, path = "/activity/jobs/{id}/dismiss", tag = "activity",
    responses((status = 200, body = Dismissed)))]
async fn dismiss_job(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Dismissed>> {
    a.require(Role::Admin)?;
    let dismissed = activity::dismiss(&s.db, a.household_id, Some(id)).await?;
    Ok(Json(Dismissed { dismissed }))
}

/// Hide every failure.
#[utoipa::path(post, path = "/activity/jobs/dismiss-failed", tag = "activity",
    responses((status = 200, body = Dismissed)))]
async fn dismiss_failed_jobs(State(s): State<AppState>, a: Auth) -> Result<Json<Dismissed>> {
    a.require(Role::Admin)?;
    let dismissed = activity::dismiss(&s.db, a.household_id, None).await?;
    Ok(Json(Dismissed { dismissed }))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PauseJobs {
    pub paused: bool,
}

/// Pause or resume all of the household's background work (owner and admins).
#[utoipa::path(put, path = "/activity/pause", tag = "activity", request_body = PauseJobs,
    responses((status = 200, body = Activity)))]
async fn pause_jobs(
    State(s): State<AppState>,
    a: Auth,
    Json(body): Json<PauseJobs>,
) -> Result<Json<Activity>> {
    a.require(Role::Admin)?;
    activity::pause(&s.db, a.household_id, body.paused).await?;
    summary(&s, &a).await
}

/// Pause a kind of work, or turn it off (owner and admins).
#[utoipa::path(put, path = "/activity/groups/{group}", tag = "activity",
    request_body = JobGroupInput,
    responses((status = 200, body = Activity), (status = 400), (status = 404)))]
async fn update_job_group(
    State(s): State<AppState>,
    a: Auth,
    Path(group): Path<String>,
    Json(body): Json<JobGroupInput>,
) -> Result<Json<Activity>> {
    a.require(Role::Admin)?;
    let services = activity::Services {
        db: &s.db,
        storage: &s.storage,
        ai: &s.config.ai,
        models: &s.models,
    };
    activity::set_group(&services, a.household_id, a.user_id, &group, body).await?;
    summary(&s, &a).await
}

/// What the sidebar shows: what runs now, and failures for the owner and admins.
#[utoipa::path(get, path = "/activity/badge", tag = "activity",
    responses((status = 200, body = ActivityBadge)))]
async fn activity_badge(State(s): State<AppState>, a: Auth) -> Result<Json<ActivityBadge>> {
    let manager = a.role >= Role::Admin;
    Ok(Json(
        activity::badge(&s.db, &s.models, a.household_id, manager).await?,
    ))
}

/// Forget old finished jobs every hour, for as long as the server runs.
pub fn schedule(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(3600));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            homy_logs::new_trace(&state.logs, async {
                match activity::cleanup(&state.db).await {
                    Ok(0) => {}
                    Ok(n) => tracing::info!(deleted = n, "old jobs deleted"),
                    Err(e) => tracing::warn!("job cleanup: {e}"),
                }
            })
            .await;
        }
    })
}
