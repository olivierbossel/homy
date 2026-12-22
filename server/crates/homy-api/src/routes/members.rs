//! Member policy (owner), the member's own preferences and usage, and household quotas.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
};
use homy_core::{
    Result,
    approvals::{self, Approval, Decision},
    members::{
        self, HouseholdQuotas, MemberPolicy, MemberUsage, Preferences, SpaceStorage, UpdatePolicy,
    },
};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_member_policy, update_member_policy))
        .routes(routes!(member_usage))
        .routes(routes!(my_usage))
        .routes(routes!(my_preferences, update_my_preferences))
        .routes(routes!(household_quotas, set_household_quotas))
        .routes(routes!(household_storage))
        .routes(routes!(list_approvals))
        .routes(routes!(decide_approval))
}

/// Uploads children asked to share with the Family, for their guardians (owner and admins).
#[utoipa::path(get, path = "/households/current/approvals", tag = "members",
    responses((status = 200, body = Vec<Approval>)))]
async fn list_approvals(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Approval>>> {
    Ok(Json(approvals::list(&s.db, &a).await?))
}

/// Share a waiting upload with the Family, or leave it in the child's own space.
#[utoipa::path(post, path = "/households/current/approvals/{kind}/{id}", tag = "members",
    params(("kind" = String, Path, description = "`document` or `photo`")),
    request_body = Decision, responses((status = 204), (status = 403), (status = 404)))]
async fn decide_approval(
    State(s): State<AppState>,
    a: Auth,
    Path((kind, id)): Path<(String, Uuid)>,
    Json(input): Json<Decision>,
) -> Result<axum::http::StatusCode> {
    approvals::decide(&s.db, &a, &kind, id, input.approve).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

/// A member's policy. The owner reads anyone's; a member their own.
#[utoipa::path(get, path = "/households/current/members/{user_id}/policy", tag = "members",
    responses((status = 200, body = MemberPolicy), (status = 403)))]
async fn get_member_policy(
    State(s): State<AppState>,
    a: Auth,
    Path(user_id): Path<Uuid>,
) -> Result<Json<MemberPolicy>> {
    Ok(Json(members::get_policy(&s.db, &a, user_id).await?))
}

/// Change what a member may use. Owner only; switching to `child` applies the child defaults.
#[utoipa::path(patch, path = "/households/current/members/{user_id}/policy", tag = "members",
    request_body = UpdatePolicy, responses((status = 200, body = MemberPolicy), (status = 403)))]
async fn update_member_policy(
    State(s): State<AppState>,
    a: Auth,
    Path(user_id): Path<Uuid>,
    Json(input): Json<UpdatePolicy>,
) -> Result<Json<MemberPolicy>> {
    Ok(Json(
        members::update_policy(&s.db, &a, user_id, input).await?,
    ))
}

/// A member's storage and AI use this month (totals only). Owner, or the member themself.
#[utoipa::path(get, path = "/households/current/members/{user_id}/usage", tag = "members",
    responses((status = 200, body = MemberUsage), (status = 403)))]
async fn member_usage(
    State(s): State<AppState>,
    a: Auth,
    Path(user_id): Path<Uuid>,
) -> Result<Json<MemberUsage>> {
    Ok(Json(members::usage(&s.db, &a, user_id).await?))
}

/// My storage and AI use this month, with my limits.
#[utoipa::path(get, path = "/me/usage", tag = "members", responses((status = 200, body = MemberUsage)))]
async fn my_usage(State(s): State<AppState>, a: Auth) -> Result<Json<MemberUsage>> {
    Ok(Json(members::usage(&s.db, &a, a.user_id).await?))
}

#[utoipa::path(get, path = "/me/preferences", tag = "members",
    responses((status = 200, body = Preferences)))]
async fn my_preferences(State(s): State<AppState>, a: Auth) -> Result<Json<Preferences>> {
    Ok(Json(members::preferences(&s.db, a.user_id).await?))
}

/// Merge preferences; an empty string clears one.
#[utoipa::path(patch, path = "/me/preferences", tag = "members", request_body = Preferences,
    responses((status = 200, body = Preferences)))]
async fn update_my_preferences(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<Preferences>,
) -> Result<Json<Preferences>> {
    Ok(Json(
        members::update_preferences(&s.db, a.user_id, input).await?,
    ))
}

#[utoipa::path(get, path = "/households/current/quotas", tag = "members",
    responses((status = 200, body = HouseholdQuotas)))]
async fn household_quotas(State(s): State<AppState>, a: Auth) -> Result<Json<HouseholdQuotas>> {
    Ok(Json(members::quotas(&s.db, a.household_id).await?))
}

/// Set the default member quota and the Family space quota (`null` = no limit). Owner only.
#[utoipa::path(put, path = "/households/current/quotas", tag = "members",
    request_body = HouseholdQuotas, responses((status = 200, body = HouseholdQuotas), (status = 403)))]
async fn set_household_quotas(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<HouseholdQuotas>,
) -> Result<Json<HouseholdQuotas>> {
    Ok(Json(members::set_quotas(&s.db, &a, input).await?))
}

/// Storage per space (Family and each member): sizes only. Owner only.
#[utoipa::path(get, path = "/households/current/storage", tag = "members",
    responses((status = 200, body = Vec<SpaceStorage>)))]
async fn household_storage(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<SpaceStorage>>> {
    Ok(Json(members::storage_overview(&s.db, &a).await?))
}
