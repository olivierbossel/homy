//! Settings → Activity: the household's background jobs, for the owner and admins.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use homy_core::{
    Result,
    activity::{self, Activity, JobItem, JobQuery},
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
        .routes(routes!(dismiss_job))
        .routes(routes!(dismiss_failed_jobs))
        .routes(routes!(pause_jobs))
        .routes(routes!(activity_badge))
}

/// What the household's background jobs are doing (owner and admins).
#[utoipa::path(get, path = "/activity", tag = "activity",
    responses((status = 200, body = Activity)))]
async fn get_activity(State(s): State<AppState>, a: Auth) -> Result<Json<Activity>> {
    a.require(Role::Admin)?;
    Ok(Json(
        activity::summary(&s.db, &s.config.ai, &s.models, a.household_id).await?,
    ))
}

/// Jobs running and waiting, failures, or the last 7 days (owner and admins).
#[utoipa::path(get, path = "/activity/jobs", tag = "activity", params(JobQuery),
    responses((status = 200, body = Vec<JobItem>)))]
async fn list_activity_jobs(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<JobQuery>,
) -> Result<Json<Vec<JobItem>>> {
    a.require(Role::Admin)?;
    Ok(Json(
        activity::list(&s.db, a.household_id, a.user_id, &q).await?,
    ))
}

/// Run a failed job again from its first attempt.
#[utoipa::path(post, path = "/activity/jobs/{id}/retry", tag = "activity",
    responses((status = 204)))]
async fn retry_job(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<axum::http::StatusCode> {
    a.require(Role::Admin)?;
    activity::retry(&s.db, a.household_id, id).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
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

/// Pause or resume the household's background work. A job already running finishes.
#[utoipa::path(put, path = "/activity/pause", tag = "activity", request_body = PauseJobs,
    responses((status = 200, body = Activity)))]
async fn pause_jobs(
    State(s): State<AppState>,
    a: Auth,
    Json(body): Json<PauseJobs>,
) -> Result<Json<Activity>> {
    a.require(Role::Admin)?;
    activity::pause(&s.db, a.household_id, body.paused).await?;
    Ok(Json(
        activity::summary(&s.db, &s.config.ai, &s.models, a.household_id).await?,
    ))
}

/// Failures to show on the Settings badge.
#[derive(Debug, Serialize, ToSchema)]
pub struct ActivityBadge {
    /// Undismissed failures; always 0 for members who don't manage the household.
    pub failed: i64,
}

#[utoipa::path(get, path = "/activity/badge", tag = "activity",
    responses((status = 200, body = ActivityBadge)))]
async fn activity_badge(State(s): State<AppState>, a: Auth) -> Result<Json<ActivityBadge>> {
    let failed = if a.role >= Role::Admin {
        activity::failed_count(&s.db, a.household_id).await?
    } else {
        0
    };
    Ok(Json(ActivityBadge { failed }))
}

/// Forget old finished jobs every hour, for as long as the server runs.
pub fn schedule(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(3600));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            match activity::cleanup(&state.db).await {
                Ok(0) => {}
                Ok(n) => tracing::info!(deleted = n, "old jobs deleted"),
                Err(e) => tracing::warn!("job cleanup: {e}"),
            }
        }
    })
}
