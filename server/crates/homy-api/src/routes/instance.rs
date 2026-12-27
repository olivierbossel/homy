//! The installation admin area: settings, households and users (sizes only, never content).

use crate::{extract::AdminAuth, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use homy_core::{
    Result,
    ai::AiTestResult,
    instance::{self, HouseholdSummary, InstanceSettings, UpdateInstanceSettings, UserSummary},
    models::{self, LocalModel, ModelsOverview},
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
        .routes(routes!(instance_models))
        .routes(routes!(download_model, delete_model))
        .routes(routes!(test_model))
        .routes(routes!(instance_about))
}

/// The server's version, its database and the last backup made before an update.
#[derive(Debug, serde::Serialize, ToSchema)]
pub struct InstanceAbout {
    pub version: String,
    /// Highest migration applied to the database.
    pub schema_version: i64,
    /// Highest migration this server knows.
    pub latest_schema_version: i64,
    /// `built-in` or `external`.
    pub database: String,
    pub last_update_backup: Option<UpdateBackup>,
    /// Disk space the logs take.
    pub log_bytes: i64,
    /// The oldest log entry kept.
    pub logs_since: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, serde::Serialize, ToSchema)]
pub struct UpdateBackup {
    pub path: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub size_bytes: u64,
}

#[utoipa::path(get, path = "/instance/about", tag = "instance",
    responses((status = 200, body = InstanceAbout), (status = 403)))]
async fn instance_about(State(s): State<AppState>, _a: AdminAuth) -> Result<Json<InstanceAbout>> {
    let schema_version = homy_db::update::schema_version(&s.db).await?;
    let last_update_backup = homy_db::update::newest_backup(&s.config.data_dir.join("backups"))
        .and_then(|p| {
            let meta = std::fs::metadata(&p).ok()?;
            Some(UpdateBackup {
                path: p.display().to_string(),
                created_at: meta.modified().ok()?.into(),
                size_bytes: meta.len(),
            })
        });
    let (log_bytes, logs_since) = homy_core::logs::usage(&s.db).await?;
    Ok(Json(InstanceAbout {
        version: env!("CARGO_PKG_VERSION").into(),
        schema_version,
        latest_schema_version: homy_db::update::latest(&homy_db::MIGRATOR),
        database: s.config.database_mode.as_str().into(),
        last_update_backup,
        log_bytes,
        logs_since,
    }))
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
    let done = instance::update(&s.db, input, s.config.allow_signup).await?;
    s.logs.apply(homy_logs::settings(&s.db).await?);
    homy_logs::Entry::new(
        homy_logs::Level::Info,
        "settings.changed",
        "the installation's settings changed",
    )
    .with(
        "settings",
        serde_json::to_value(&done).map_err(homy_core::Error::internal)?,
    )
    .record();
    Ok(Json(done))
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

/// The catalog of models this server can download and run, with their state and disk use.
#[utoipa::path(get, path = "/instance/models", tag = "instance",
    responses((status = 200, body = ModelsOverview)))]
async fn instance_models(State(s): State<AppState>, _a: AdminAuth) -> Result<Json<ModelsOverview>> {
    Ok(Json(models::list(&s.db, &s.models).await?))
}

/// Start downloading a model (checked against its SHA-256). Poll the list for progress.
#[utoipa::path(put, path = "/instance/models/{id}", tag = "instance",
    responses((status = 202, body = LocalModel), (status = 409)))]
async fn download_model(
    State(s): State<AppState>,
    _a: AdminAuth,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<LocalModel>)> {
    let m = models::download(&s.db, s.models.clone(), &s.config.ai, &id).await?;
    Ok((StatusCode::ACCEPTED, Json(m)))
}

/// Delete a model from this server, or cancel its download. What used it goes back to its default.
#[utoipa::path(delete, path = "/instance/models/{id}", tag = "instance",
    responses((status = 204)))]
async fn delete_model(
    State(s): State<AppState>,
    _a: AdminAuth,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    models::remove(&s.db, &s.models, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Load a downloaded model and run it once.
#[utoipa::path(post, path = "/instance/models/{id}/test", tag = "instance",
    responses((status = 200, body = AiTestResult)))]
async fn test_model(
    State(s): State<AppState>,
    _a: AdminAuth,
    Path(id): Path<String>,
) -> Result<Json<AiTestResult>> {
    Ok(Json(models::test(&s.db, &s.models, &id).await))
}
