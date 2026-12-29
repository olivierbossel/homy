//! Connected storages: the household owner connects S3, WebDAV, SFTP or SMB storages and routes
//! the household's data to them.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use homy_core::{
    Result,
    households::Role,
    storage::{
        ExportKey, ExportedKey, Location, MoveStatus, NewLocation, Route, SetPrivateEncryption,
        SetRoutes, StorageOverview, UpdateLocation,
        browse::{self, BrowseStorage, FolderListing, ServerFolder},
        import::{self, Import, NewImport, UpdateImport},
        locations,
    },
};
use serde::Deserialize;
use utoipa::IntoParams;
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
        .routes(routes!(list_storage_imports))
        .routes(routes!(create_storage_import))
        .routes(routes!(update_storage_import, delete_storage_import))
        .routes(routes!(scan_storage_import))
        .routes(routes!(list_storage_folders))
        .routes(routes!(browse_storage_folders))
        .routes(routes!(create_storage_folder))
        .routes(routes!(list_server_folders, create_server_folder))
}

#[derive(Debug, Deserialize, IntoParams)]
struct FolderQuery {
    /// The folder to list; the top when left out.
    #[serde(default)]
    path: String,
}

/// The folders of a connected storage, one level at a time, from its top (owner).
#[utoipa::path(get, path = "/storage/locations/{id}/folders", tag = "storage",
    params(("id" = Uuid, Path), FolderQuery),
    responses((status = 200, body = FolderListing), (status = 400), (status = 403), (status = 404)))]
async fn list_storage_folders(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(q): Query<FolderQuery>,
) -> Result<Json<FolderListing>> {
    Ok(Json(
        browse::location(&s.db, &s.storage, &a, id, &q.path).await?,
    ))
}

/// The folders of a storage from its settings, before they are saved.
#[utoipa::path(post, path = "/storage/folders/browse", tag = "storage", request_body = BrowseStorage,
    responses((status = 200, body = FolderListing), (status = 400), (status = 403), (status = 404)))]
async fn browse_storage_folders(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<BrowseStorage>,
) -> Result<Json<FolderListing>> {
    Ok(Json(browse::settings(&s.db, &s.storage, &a, input).await?))
}

/// Make a folder on a storage from its settings, before they are saved.
#[utoipa::path(post, path = "/storage/folders", tag = "storage", request_body = BrowseStorage,
    responses((status = 201, body = FolderListing), (status = 400), (status = 403)))]
async fn create_storage_folder(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<BrowseStorage>,
) -> Result<(StatusCode, Json<FolderListing>)> {
    let made = browse::create(&s.db, &s.storage, &a, input).await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// The server's folders an installation admin may connect, one level at a time.
#[utoipa::path(get, path = "/storage/server-folders", tag = "storage", params(FolderQuery),
    responses((status = 200, body = FolderListing), (status = 400), (status = 403)))]
async fn list_server_folders(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<FolderQuery>,
) -> Result<Json<FolderListing>> {
    Ok(Json(browse::server(&s.db, &s.storage, &a, &q.path).await?))
}

/// Make a folder on the server, in one that may be connected.
#[utoipa::path(post, path = "/storage/server-folders", tag = "storage", request_body = ServerFolder,
    responses((status = 201, body = FolderListing), (status = 400), (status = 403)))]
async fn create_server_folder(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<ServerFolder>,
) -> Result<(StatusCode, Json<FolderListing>)> {
    let made = browse::create_server(&s.db, &s.storage, &a, &input.path).await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Folders of the household's storages indexed in place (owner).
#[utoipa::path(get, path = "/storage/imports", tag = "storage",
    responses((status = 200, body = Vec<Import>), (status = 403)))]
async fn list_storage_imports(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Import>>> {
    Ok(Json(import::list(&s.db, &a).await?))
}

/// Index a folder of a storage as photos or documents, without copying its files.
#[utoipa::path(post, path = "/storage/locations/{id}/imports", tag = "storage",
    request_body = NewImport,
    responses((status = 201, body = Import), (status = 400), (status = 403), (status = 409)))]
async fn create_storage_import(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<NewImport>,
) -> Result<(StatusCode, Json<Import>)> {
    Ok((
        StatusCode::CREATED,
        Json(import::create(&s.db, &a, id, input).await?),
    ))
}

/// Change whether deleting an imported item deletes its file on the storage.
#[utoipa::path(patch, path = "/storage/imports/{id}", tag = "storage", request_body = UpdateImport,
    responses((status = 200, body = Import), (status = 404)))]
async fn update_storage_import(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateImport>,
) -> Result<Json<Import>> {
    Ok(Json(import::update(&s.db, &a, id, input).await?))
}

/// Stop indexing the folder: its items leave Homy, its files stay on the storage.
#[utoipa::path(delete, path = "/storage/imports/{id}", tag = "storage",
    responses((status = 204), (status = 404)))]
async fn delete_storage_import(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    import::delete(&s.db, &s.storage, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Scan the folder again now.
#[utoipa::path(post, path = "/storage/imports/{id}/scan", tag = "storage",
    responses((status = 200, body = Import), (status = 404)))]
async fn scan_storage_import(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Import>> {
    Ok(Json(import::rescan(&s.db, &a, id).await?))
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
            homy_logs::new_trace(&state.logs, async {
                if let Err(e) = locations::refresh_all(&state.db, &state.storage).await {
                    tracing::warn!("storage checks: {e}");
                }
                if let Err(e) = import::rescan_due(&state.db).await {
                    tracing::warn!("import rescans: {e}");
                }
                if let Err(e) = homy_core::uploads::purge_expired(&state.db, &state.storage).await {
                    tracing::warn!("expired uploads: {e}");
                }
                if let Err(e) = homy_core::files_edit::sweep(&state.db, &state.storage).await {
                    tracing::warn!("file versions: {e}");
                }
                if let Err(e) = homy_core::files_ops::sweep(&state.db, &state.storage).await {
                    tracing::warn!("files trash: {e}");
                }
                if let Err(e) = homy_core::photos::shared::sweep(&state.db, &state.storage).await {
                    tracing::warn!("visitors' photos: {e}");
                }
                if let Err(e) =
                    homy_core::documents::scans::purge_expired(&state.db, &state.storage).await
                {
                    tracing::warn!("expired scans: {e}");
                }
            })
            .await;
        }
    })
}
