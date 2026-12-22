//! Connected storages: the household owner connects S3, WebDAV, SFTP or SMB storages and routes
//! the household's data to them.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use homy_core::{
    Result,
    households::Role,
    storage::{
        ExportKey, ExportedKey, Location, MoveStatus, NewLocation, Route, SetPrivateEncryption,
        SetRoutes, StorageOverview, UpdateLocation, locations,
    },
};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(storage_overview))
        .routes(routes!(create_storage_location))
        .routes(routes!(test_storage_location))
        .routes(routes!(update_storage_location, delete_storage_location))
        .routes(routes!(check_storage_location))
        .routes(routes!(empty_storage_location))
        .routes(routes!(set_storage_routes))
        .routes(routes!(move_storage_files))
        .routes(routes!(set_private_encryption))
        .routes(routes!(export_storage_key))
}

/// Encrypt members' private files, wherever they are stored (or stop).
#[utoipa::path(put, path = "/storage/private-encryption", tag = "storage",
    request_body = SetPrivateEncryption, responses((status = 200, body = MoveStatus)))]
async fn set_private_encryption(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<SetPrivateEncryption>,
) -> Result<Json<MoveStatus>> {
    Ok(Json(
        locations::set_private_encryption(&s.db, &a, input).await?,
    ))
}

/// Export an encryption key, to open files without Homy (`age -d -i key.txt file.age`).
#[utoipa::path(post, path = "/storage/keys/export", tag = "storage", request_body = ExportKey,
    responses((status = 200, body = ExportedKey), (status = 403), (status = 404)))]
async fn export_storage_key(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<ExportKey>,
) -> Result<Json<ExportedKey>> {
    Ok(Json(
        locations::export_key(&s.db, &s.storage, &a, input).await?,
    ))
}

/// The household's storages, where each kind of data goes, and moves in progress (owner).
#[utoipa::path(get, path = "/storage", tag = "storage",
    responses((status = 200, body = StorageOverview), (status = 403)))]
async fn storage_overview(State(s): State<AppState>, a: Auth) -> Result<Json<StorageOverview>> {
    Ok(Json(locations::overview(&s.db, &s.storage, &a).await?))
}

/// Connect a storage. The connection is tested before it is saved.
#[utoipa::path(post, path = "/storage/locations", tag = "storage", request_body = NewLocation,
    responses((status = 201, body = Location), (status = 400), (status = 403)))]
async fn create_storage_location(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewLocation>,
) -> Result<(StatusCode, Json<Location>)> {
    let l = locations::create(&s.db, &s.storage, &a, input).await?;
    Ok((StatusCode::CREATED, Json(l)))
}

/// Test a storage's settings without saving them.
#[utoipa::path(post, path = "/storage/locations/test", tag = "storage", request_body = NewLocation,
    responses((status = 204), (status = 400), (status = 403)))]
async fn test_storage_location(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewLocation>,
) -> Result<StatusCode> {
    locations::try_settings(&s.db, &s.storage, &a, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Rename a storage, or change how to reach it (secrets left out are kept).
#[utoipa::path(patch, path = "/storage/locations/{id}", tag = "storage",
    request_body = UpdateLocation, responses((status = 200, body = Location), (status = 409)))]
async fn update_storage_location(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateLocation>,
) -> Result<Json<Location>> {
    Ok(Json(
        locations::update(&s.db, &s.storage, &a, id, input).await?,
    ))
}

/// Remove a storage with no files left on it.
#[utoipa::path(delete, path = "/storage/locations/{id}", tag = "storage",
    responses((status = 204), (status = 409)))]
async fn delete_storage_location(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    locations::delete(&s.db, &s.storage, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Test a storage now.
#[utoipa::path(post, path = "/storage/locations/{id}/check", tag = "storage",
    responses((status = 200, body = Location)))]
async fn check_storage_location(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Location>> {
    a.require(Role::Owner)?;
    Ok(Json(
        locations::check(&s.db, &s.storage, a.household_id, id).await?,
    ))
}

/// Stop sending data to a storage and move its files where their routes now point.
#[utoipa::path(post, path = "/storage/locations/{id}/empty", tag = "storage",
    responses((status = 200, body = MoveStatus)))]
async fn empty_storage_location(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<MoveStatus>> {
    Ok(Json(locations::empty(&s.db, &a, id).await?))
}

/// Choose where each kind of data goes; optionally move the files already stored.
#[utoipa::path(put, path = "/storage/routes", tag = "storage", request_body = SetRoutes,
    responses((status = 200, body = Vec<Route>)))]
async fn set_storage_routes(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<SetRoutes>,
) -> Result<Json<Vec<Route>>> {
    Ok(Json(locations::set_routes(&s.db, &a, input).await?))
}

/// Move every file to where its route points.
#[utoipa::path(post, path = "/storage/moves", tag = "storage",
    responses((status = 200, body = MoveStatus)))]
async fn move_storage_files(State(s): State<AppState>, a: Auth) -> Result<Json<MoveStatus>> {
    a.require(Role::Owner)?;
    Ok(Json(locations::move_all(&s.db, a.household_id).await?))
}

/// Test every connected storage every 10 minutes, for as long as the server runs.
pub fn schedule(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(600));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            if let Err(e) = locations::refresh_all(&state.db, &state.storage).await {
                tracing::warn!("storage checks: {e}");
            }
        }
    })
}
