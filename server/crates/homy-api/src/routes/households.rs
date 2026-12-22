use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use homy_core::{
    Result,
    apps::{self, AppInfo},
    auth::User,
    households::{self, CreateInvite, Household, Invite, Member, Role, SetApps, UpdateHousehold},
    members::{self, MemberPolicy, Preferences},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(me))
        .routes(routes!(create_household))
        .routes(routes!(update_current))
        .routes(routes!(set_household_apps))
        .routes(routes!(app_catalog))
        .routes(routes!(list_members))
        .routes(routes!(update_member, remove_member))
        .routes(routes!(create_invite))
        .routes(routes!(accept_invite))
}

#[derive(Serialize, ToSchema)]
struct Me {
    user: User,
    households: Vec<Household>,
    current_household_id: Uuid,
    role: Role,
    /// What the owner lets me use in the current household.
    policy: MemberPolicy,
    /// Child members whose private items I supervise.
    supervised: Vec<Uuid>,
    preferences: Preferences,
}

/// The current user, their households, and the household this request is bound to.
#[utoipa::path(get, path = "/me", tag = "households", responses((status = 200, body = Me)))]
async fn me(State(s): State<AppState>, a: Auth) -> Result<Json<Me>> {
    let user: User = sqlx::query_as("SELECT id, email, name, created_at FROM users WHERE id = $1")
        .bind(a.user_id)
        .fetch_one(&s.db)
        .await?;
    let households = households::list_for_user(&s.db, a.user_id).await?;
    Ok(Json(Me {
        user,
        households,
        current_household_id: a.household_id,
        role: a.role,
        policy: a.policy.clone(),
        supervised: a.supervised.clone(),
        preferences: members::preferences(&s.db, a.user_id).await?,
    }))
}

#[derive(Deserialize, ToSchema)]
struct CreateHouseholdInput {
    name: String,
}

#[utoipa::path(post, path = "/households", tag = "households", request_body = CreateHouseholdInput,
    responses((status = 201, body = Household)))]
async fn create_household(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<CreateHouseholdInput>,
) -> Result<(StatusCode, Json<Household>)> {
    Ok((
        StatusCode::CREATED,
        Json(households::create(&s.db, a.user_id, &input.name).await?),
    ))
}

#[utoipa::path(patch, path = "/households/current", tag = "households", request_body = UpdateHousehold,
    responses((status = 200, body = Household)))]
async fn update_current(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<UpdateHousehold>,
) -> Result<Json<Household>> {
    Ok(Json(households::update(&s.db, &a, input).await?))
}

/// Choose which apps are on for the household. Owner only; turned-off apps keep their data.
#[utoipa::path(put, path = "/households/current/apps", tag = "households", request_body = SetApps,
    responses((status = 200, body = Household), (status = 400), (status = 403)))]
async fn set_household_apps(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<SetApps>,
) -> Result<Json<Household>> {
    Ok(Json(households::set_apps(&s.db, &a, input).await?))
}

/// Every app a household can turn on, with the apps each one requires.
#[utoipa::path(get, path = "/apps/catalog", tag = "households",
    responses((status = 200, body = Vec<AppInfo>)))]
async fn app_catalog(_a: Auth) -> Json<Vec<AppInfo>> {
    Json(apps::catalog())
}

#[utoipa::path(get, path = "/households/current/members", tag = "households",
    responses((status = 200, body = Vec<Member>)))]
async fn list_members(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Member>>> {
    Ok(Json(households::list_members(&s.db, &a).await?))
}

#[derive(Deserialize, ToSchema)]
struct UpdateMemberInput {
    role: Role,
}

#[utoipa::path(patch, path = "/households/current/members/{user_id}", tag = "households",
    request_body = UpdateMemberInput, responses((status = 204)))]
async fn update_member(
    State(s): State<AppState>,
    a: Auth,
    Path(user_id): Path<Uuid>,
    Json(input): Json<UpdateMemberInput>,
) -> Result<StatusCode> {
    households::set_role(&s.db, &a, user_id, input.role).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/households/current/members/{user_id}", tag = "households",
    responses((status = 204)))]
async fn remove_member(
    State(s): State<AppState>,
    a: Auth,
    Path(user_id): Path<Uuid>,
) -> Result<StatusCode> {
    households::remove_member(&s.db, &a, user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/households/current/invites", tag = "households",
    request_body = CreateInvite, responses((status = 201, body = Invite)))]
async fn create_invite(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<CreateInvite>,
) -> Result<(StatusCode, Json<Invite>)> {
    Ok((
        StatusCode::CREATED,
        Json(households::create_invite(&s.db, &a, input).await?),
    ))
}

#[derive(Deserialize, ToSchema)]
struct AcceptInviteInput {
    code: String,
}

/// Join a household with an invite code.
#[utoipa::path(post, path = "/invites/accept", tag = "households", request_body = AcceptInviteInput,
    responses((status = 200, body = Household)))]
async fn accept_invite(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<AcceptInviteInput>,
) -> Result<Json<Household>> {
    Ok(Json(
        households::accept_invite(&s.db, a.user_id, &input.code).await?,
    ))
}
