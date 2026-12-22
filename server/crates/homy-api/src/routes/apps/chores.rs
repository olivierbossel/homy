//! Chores and pocket money.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use homy_core::{
    Result,
    chores::{
        self, ChoreBoard, DayQuery, Decision, NewChore, NewEntry, Pocket, PocketEntry,
        SetAllowance, UpdateChore,
    },
};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(chore_board, create_chore))
        .routes(routes!(update_chore, archive_chore))
        .routes(routes!(complete_chore, undo_chore))
        .routes(routes!(decide_chore))
        .routes(routes!(list_pockets))
        .routes(routes!(pocket_entries, add_pocket_entry))
        .routes(routes!(set_allowance, stop_allowance))
}

#[derive(Serialize, ToSchema)]
struct Created {
    id: Uuid,
}

/// This period's chores, and for parents the ticks waiting for their OK.
#[utoipa::path(get, path = "/chores", tag = "chores", params(DayQuery),
    responses((status = 200, body = ChoreBoard)))]
async fn chore_board(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<DayQuery>,
) -> Result<Json<ChoreBoard>> {
    Ok(Json(chores::board(&s.db, &a, q.day()).await?))
}

/// Add a chore. Parents only.
#[utoipa::path(post, path = "/chores", tag = "chores", request_body = NewChore,
    responses((status = 201, body = Created), (status = 403)))]
async fn create_chore(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewChore>,
) -> Result<(StatusCode, Json<Created>)> {
    let id = chores::create(&s.db, &a, input).await?;
    Ok((StatusCode::CREATED, Json(Created { id })))
}

/// Change a chore. Parents only.
#[utoipa::path(patch, path = "/chores/{id}", tag = "chores", request_body = UpdateChore,
    responses((status = 204), (status = 403), (status = 404)))]
async fn update_chore(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateChore>,
) -> Result<StatusCode> {
    chores::update(&s.db, &a, id, input).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Remove a chore (its history stays). Parents only.
#[utoipa::path(delete, path = "/chores/{id}", tag = "chores",
    responses((status = 204), (status = 403), (status = 404)))]
async fn archive_chore(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    chores::archive(&s.db, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Tick a chore for this period. A child's tick waits for a parent's OK.
#[utoipa::path(post, path = "/chores/{id}/done", tag = "chores", params(DayQuery),
    responses((status = 204), (status = 403), (status = 409)))]
async fn complete_chore(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(q): Query<DayQuery>,
) -> Result<StatusCode> {
    chores::complete(&s.db, &a, id, q.day()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Untick a chore: the doer while it waits, or a parent.
#[utoipa::path(delete, path = "/chores/{id}/done", tag = "chores", params(DayQuery),
    responses((status = 204), (status = 404)))]
async fn undo_chore(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(q): Query<DayQuery>,
) -> Result<StatusCode> {
    chores::undo(&s.db, &a, id, q.day()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Approve (and pay the reward) or reject a child's tick. Parents only.
#[utoipa::path(post, path = "/chores/completions/{id}", tag = "chores", params(DayQuery),
    request_body = Decision, responses((status = 204), (status = 403), (status = 404)))]
async fn decide_chore(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(q): Query<DayQuery>,
    Json(input): Json<Decision>,
) -> Result<StatusCode> {
    chores::decide(&s.db, &a, id, input.approve, q.day()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Pocket money: every child's for parents, their own for a child.
#[utoipa::path(get, path = "/pocket", tag = "chores", params(DayQuery),
    responses((status = 200, body = Vec<Pocket>)))]
async fn list_pockets(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<DayQuery>,
) -> Result<Json<Vec<Pocket>>> {
    Ok(Json(chores::pockets(&s.db, &a, q.day()).await?))
}

/// A child's pocket money history (latest 100).
#[utoipa::path(get, path = "/pocket/{user_id}/entries", tag = "chores",
    responses((status = 200, body = Vec<PocketEntry>), (status = 404)))]
async fn pocket_entries(
    State(s): State<AppState>,
    a: Auth,
    Path(user_id): Path<Uuid>,
) -> Result<Json<Vec<PocketEntry>>> {
    Ok(Json(chores::entries(&s.db, &a, user_id).await?))
}

/// Add money (parents) or note what was spent (the child too).
#[utoipa::path(post, path = "/pocket/{user_id}/entries", tag = "chores", params(DayQuery),
    request_body = NewEntry, responses((status = 204), (status = 403), (status = 404)))]
async fn add_pocket_entry(
    State(s): State<AppState>,
    a: Auth,
    Path(user_id): Path<Uuid>,
    Query(q): Query<DayQuery>,
    Json(input): Json<NewEntry>,
) -> Result<StatusCode> {
    chores::add_entry(&s.db, &a, user_id, input, q.day()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Set a child's allowance. Parents only.
#[utoipa::path(put, path = "/pocket/{user_id}/allowance", tag = "chores", params(DayQuery),
    request_body = SetAllowance, responses((status = 204), (status = 403)))]
async fn set_allowance(
    State(s): State<AppState>,
    a: Auth,
    Path(user_id): Path<Uuid>,
    Query(q): Query<DayQuery>,
    Json(input): Json<SetAllowance>,
) -> Result<StatusCode> {
    chores::set_allowance(&s.db, &a, user_id, input, q.day()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Stop a child's allowance. Parents only.
#[utoipa::path(delete, path = "/pocket/{user_id}/allowance", tag = "chores",
    responses((status = 204), (status = 403)))]
async fn stop_allowance(
    State(s): State<AppState>,
    a: Auth,
    Path(user_id): Path<Uuid>,
) -> Result<StatusCode> {
    chores::stop_allowance(&s.db, &a, user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
