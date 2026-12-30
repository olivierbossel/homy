//! Rewards and pocket money.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::NaiveDate;
use homy_core::{
    Result,
    chores::DayQuery,
    rewards::{
        self, NewReward, RewardPage, RewardProgress, UpdateReward,
        pocket::{self, NewEntry, Pocket, PocketEntry, SetAllowance},
        wins::{self, Decision},
    },
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(reward_page, offer_reward))
        .routes(routes!(update_reward, end_reward))
        .routes(routes!(reward_progress))
        .routes(routes!(reward_reached))
        .routes(routes!(decide_reward, take_back_reward))
        .routes(routes!(give_reward))
        .routes(routes!(list_pockets))
        .routes(routes!(pocket_entries, add_pocket_entry))
        .routes(routes!(set_allowance, stop_allowance))
}

#[derive(Debug, Deserialize, IntoParams)]
struct PageQuery {
    /// Whose page: a child's, for parents (default: the member's own).
    member: Option<Uuid>,
    /// The member's local day (default: today in UTC).
    today: Option<NaiveDate>,
}

#[derive(Serialize, ToSchema)]
struct OfferedReward {
    id: Uuid,
}

/// What a member can win, has won, and their pocket money; for parents also what waits for their OK and
/// the prizes to give.
#[utoipa::path(get, path = "/rewards", tag = "rewards", params(PageQuery),
    responses((status = 200, body = RewardPage), (status = 404)))]
async fn reward_page(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<PageQuery>,
) -> Result<Json<RewardPage>> {
    let today = DayQuery { today: q.today }.day();
    Ok(Json(rewards::page(&s.db, &a, q.member, today).await?))
}

/// Offer a reward for a challenge, for a chore done several times in a row (streak) or for a goal of the
/// family. The reward of one chore or one task is set on that chore or task.
#[utoipa::path(post, path = "/rewards", tag = "rewards", params(DayQuery), request_body = NewReward,
    responses((status = 201, body = OfferedReward), (status = 403)))]
async fn offer_reward(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<DayQuery>,
    Json(input): Json<NewReward>,
) -> Result<(StatusCode, Json<OfferedReward>)> {
    let id = rewards::create(&s.db, &a, input, q.day()).await?;
    Ok((StatusCode::CREATED, Json(OfferedReward { id })))
}

/// Change what is offered.
#[utoipa::path(patch, path = "/rewards/{id}", tag = "rewards", request_body = UpdateReward,
    responses((status = 204), (status = 403), (status = 404)))]
async fn update_reward(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateReward>,
) -> Result<StatusCode> {
    rewards::update(&s.db, &a, id, input).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Offer it no more (what was won stays).
#[utoipa::path(delete, path = "/rewards/{id}", tag = "rewards",
    responses((status = 204), (status = 403), (status = 404)))]
async fn end_reward(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    rewards::end(&s.db, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Say how many times a challenge is done. At its target it is won, once a parent agrees for a child.
#[utoipa::path(post, path = "/rewards/{id}/progress", tag = "rewards", params(DayQuery),
    request_body = RewardProgress, responses((status = 204), (status = 404), (status = 409)))]
async fn reward_progress(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(q): Query<DayQuery>,
    Json(input): Json<RewardProgress>,
) -> Result<StatusCode> {
    rewards::progress(&s.db, &a, id, input, q.day()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Say that a goal of the family is reached: everyone wins it. Parents only.
#[utoipa::path(post, path = "/rewards/{id}/reached", tag = "rewards", params(DayQuery),
    responses((status = 204), (status = 403), (status = 404)))]
async fn reward_reached(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(q): Query<DayQuery>,
) -> Result<StatusCode> {
    rewards::reached(&s.db, &a, id, q.day()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Agree that something with a reward was done, or not. Parents only.
#[utoipa::path(post, path = "/rewards/wins/{id}", tag = "rewards", params(DayQuery),
    request_body = Decision, responses((status = 204), (status = 403), (status = 404)))]
async fn decide_reward(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(q): Query<DayQuery>,
    Json(input): Json<Decision>,
) -> Result<StatusCode> {
    wins::decide(&s.db, &a, id, input.approve, q.day()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Take back something that was won, and its money.
#[utoipa::path(delete, path = "/rewards/wins/{id}", tag = "rewards",
    responses((status = 204), (status = 403), (status = 404)))]
async fn take_back_reward(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    wins::take_back(&s.db, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Say that a prize was handed over.
#[utoipa::path(post, path = "/rewards/wins/{id}/given", tag = "rewards",
    responses((status = 204), (status = 403), (status = 404)))]
async fn give_reward(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    wins::give(&s.db, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Pocket money: the member's own, and for parents every child's.
#[utoipa::path(get, path = "/pocket", tag = "rewards", params(DayQuery),
    responses((status = 200, body = Vec<Pocket>)))]
async fn list_pockets(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<DayQuery>,
) -> Result<Json<Vec<Pocket>>> {
    Ok(Json(pocket::pockets(&s.db, &a, q.day()).await?))
}

/// A member's pocket money history (latest 100).
#[utoipa::path(get, path = "/pocket/{user_id}/entries", tag = "rewards",
    responses((status = 200, body = Vec<PocketEntry>), (status = 404)))]
async fn pocket_entries(
    State(s): State<AppState>,
    a: Auth,
    Path(user_id): Path<Uuid>,
) -> Result<Json<Vec<PocketEntry>>> {
    Ok(Json(pocket::entries(&s.db, &a, user_id).await?))
}

/// Add money (parents) or note what was spent (the member themselves too).
#[utoipa::path(post, path = "/pocket/{user_id}/entries", tag = "rewards", params(DayQuery),
    request_body = NewEntry, responses((status = 204), (status = 403), (status = 404)))]
async fn add_pocket_entry(
    State(s): State<AppState>,
    a: Auth,
    Path(user_id): Path<Uuid>,
    Query(q): Query<DayQuery>,
    Json(input): Json<NewEntry>,
) -> Result<StatusCode> {
    pocket::add_entry(&s.db, &a, user_id, input, q.day()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Set a child's allowance. Parents only.
#[utoipa::path(put, path = "/pocket/{user_id}/allowance", tag = "rewards", params(DayQuery),
    request_body = SetAllowance, responses((status = 204), (status = 403)))]
async fn set_allowance(
    State(s): State<AppState>,
    a: Auth,
    Path(user_id): Path<Uuid>,
    Query(q): Query<DayQuery>,
    Json(input): Json<SetAllowance>,
) -> Result<StatusCode> {
    pocket::set_allowance(&s.db, &a, user_id, input, q.day()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Stop a child's allowance. Parents only.
#[utoipa::path(delete, path = "/pocket/{user_id}/allowance", tag = "rewards",
    responses((status = 204), (status = 403)))]
async fn stop_allowance(
    State(s): State<AppState>,
    a: Auth,
    Path(user_id): Path<Uuid>,
) -> Result<StatusCode> {
    pocket::stop_allowance(&s.db, &a, user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
