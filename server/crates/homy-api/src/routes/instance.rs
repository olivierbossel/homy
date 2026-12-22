//! The installation admin area: settings, households and users (sizes only, never content).

use crate::{extract::AdminAuth, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use homy_core::{
    Result,
    instance::{self, HouseholdSummary, InstanceSettings, UpdateInstanceSettings, UserSummary},
};
use serde::Deserialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(instance_settings, update_instance_settings))
        .routes(routes!(instance_households))
        .routes(routes!(delete_instance_household))
        .routes(routes!(instance_users))
        .routes(routes!(update_instance_user))
}

#[utoipa::path(get, path = "/instance/settings", tag = "instance",
    responses((status = 200, body = InstanceSettings), (status = 403)))]
async fn instance_settings(
    State(s): State<AppState>,
    _a: AdminAuth,
) -> Result<Json<InstanceSettings>> {
    Ok(Json(
        instance::settings(&s.db, s.config.allow_signup).await?,
    ))
}

#[utoipa::path(patch, path = "/instance/settings", tag = "instance",
    request_body = UpdateInstanceSettings, responses((status = 200, body = InstanceSettings)))]
async fn update_instance_settings(
    State(s): State<AppState>,
    _a: AdminAuth,
    Json(input): Json<UpdateInstanceSettings>,
) -> Result<Json<InstanceSettings>> {
    Ok(Json(
        instance::update(&s.db, input, s.config.allow_signup).await?,
    ))
}

/// Every household, with its owner and size.
#[utoipa::path(get, path = "/instance/households", tag = "instance",
    responses((status = 200, body = Vec<HouseholdSummary>)))]
async fn instance_households(
    State(s): State<AppState>,
    _a: AdminAuth,
) -> Result<Json<Vec<HouseholdSummary>>> {
    Ok(Json(instance::households(&s.db).await?))
}

/// Delete a household and everything in it.
#[utoipa::path(delete, path = "/instance/households/{id}", tag = "instance",
    responses((status = 204), (status = 404)))]
async fn delete_instance_household(
    State(s): State<AppState>,
    _a: AdminAuth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    homy_core::households::delete(&s.db, &s.storage, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/instance/users", tag = "instance",
    responses((status = 200, body = Vec<UserSummary>)))]
async fn instance_users(
    State(s): State<AppState>,
    _a: AdminAuth,
) -> Result<Json<Vec<UserSummary>>> {
    Ok(Json(instance::users(&s.db).await?))
}

#[derive(Deserialize, ToSchema)]
struct UpdateUserInput {
    is_admin: bool,
}

/// Grant or take away admin rights. The installation keeps at least one admin.
#[utoipa::path(patch, path = "/instance/users/{id}", tag = "instance",
    request_body = UpdateUserInput, responses((status = 200, body = UserSummary), (status = 400)))]
async fn update_instance_user(
    State(s): State<AppState>,
    _a: AdminAuth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateUserInput>,
) -> Result<Json<UserSummary>> {
    Ok(Json(instance::set_admin(&s.db, id, input.is_admin).await?))
}
