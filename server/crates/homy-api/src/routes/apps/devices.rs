//! Phone backup devices, part of Photos. A member sees and changes only their own devices.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use homy_core::{
    Result,
    photos::devices::{
        self, AssetCheck, AssetState, AssetStates, BackedUp, BackedUpQuery, Device, DeviceFolder,
        ForgetAssets, NewAsset, NewDevice, UpdateDevice,
    },
};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_devices, register_device))
        .routes(routes!(get_device, update_device, delete_device))
        .routes(routes!(device_folders, set_device_folders))
        .routes(routes!(check_assets))
        .routes(routes!(add_asset))
        .routes(routes!(backed_up_assets))
        .routes(routes!(forget_assets))
        .layer(tower_http::add_extension::AddExtensionLayer::new(
            crate::extract::NoGuests,
        ))
}

/// Your devices that back up photos.
#[utoipa::path(get, path = "/devices", tag = "devices",
    responses((status = 200, body = Vec<Device>)))]
async fn list_devices(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Device>>> {
    Ok(Json(devices::list(&s.db, &a.viewer()).await?))
}

/// Register this phone for photo backup.
#[utoipa::path(post, path = "/devices", tag = "devices", request_body = NewDevice,
    responses((status = 201, body = Device)))]
async fn register_device(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewDevice>,
) -> Result<(StatusCode, Json<Device>)> {
    let d = devices::register(&s.db, &a.viewer(), input).await?;
    Ok((StatusCode::CREATED, Json(d)))
}

#[utoipa::path(get, path = "/devices/{id}", tag = "devices",
    responses((status = 200, body = Device), (status = 404)))]
async fn get_device(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Device>> {
    Ok(Json(devices::get(&s.db, &a.viewer(), id).await?))
}

/// Rename a device, change how it backs up, or report its progress.
#[utoipa::path(patch, path = "/devices/{id}", tag = "devices", request_body = UpdateDevice,
    responses((status = 200, body = Device)))]
async fn update_device(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateDevice>,
) -> Result<Json<Device>> {
    Ok(Json(devices::update(&s.db, &a.viewer(), id, input).await?))
}

/// Forget a device. Its photos stay in Homy.
#[utoipa::path(delete, path = "/devices/{id}", tag = "devices",
    responses((status = 204)))]
async fn delete_device(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    devices::delete(&s.db, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The phone's folders and where each one's photos go.
#[utoipa::path(get, path = "/devices/{id}/folders", tag = "devices",
    responses((status = 200, body = Vec<DeviceFolder>)))]
async fn device_folders(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<DeviceFolder>>> {
    Ok(Json(devices::folders(&s.db, &a.viewer(), id).await?))
}

/// Replace the phone's folders and their rules.
#[utoipa::path(put, path = "/devices/{id}/folders", tag = "devices",
    request_body = Vec<DeviceFolder>, responses((status = 200, body = Vec<DeviceFolder>)))]
async fn set_device_folders(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<Vec<DeviceFolder>>,
) -> Result<Json<Vec<DeviceFolder>>> {
    Ok(Json(
        devices::set_folders(&s.db, &a.viewer(), id, input).await?,
    ))
}

/// Which of these phone assets Homy already has (by content, across what you can see).
#[utoipa::path(post, path = "/devices/{id}/assets/check", tag = "devices",
    request_body = AssetCheck, responses((status = 200, body = AssetStates)))]
async fn check_assets(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<AssetCheck>,
) -> Result<Json<AssetStates>> {
    Ok(Json(devices::check(&s.db, &a.viewer(), id, input).await?))
}

/// Take a complete upload as a phone asset, filed by its folder's rule.
#[utoipa::path(post, path = "/devices/{id}/assets", tag = "devices",
    request_body = NewAsset, responses((status = 201, body = AssetState)))]
async fn add_asset(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<NewAsset>,
) -> Result<(StatusCode, Json<AssetState>)> {
    let st = devices::add_asset(&s.db, &s.storage, &a.viewer(), id, input).await?;
    Ok((StatusCode::CREATED, Json(st)))
}

/// Phone assets safely stored in Homy, which the phone can free up.
#[utoipa::path(get, path = "/devices/{id}/backed-up", tag = "devices", params(BackedUpQuery),
    responses((status = 200, body = BackedUp)))]
async fn backed_up_assets(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(q): Query<BackedUpQuery>,
) -> Result<Json<BackedUp>> {
    Ok(Json(devices::backed_up(&s.db, &a.viewer(), id, q).await?))
}

/// Forget phone assets the phone freed up. Their photos stay in Homy.
#[utoipa::path(post, path = "/devices/{id}/assets/forget", tag = "devices",
    request_body = ForgetAssets, responses((status = 204)))]
async fn forget_assets(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<ForgetAssets>,
) -> Result<StatusCode> {
    devices::forget(&s.db, &a.viewer(), id, input).await?;
    Ok(StatusCode::NO_CONTENT)
}
