//! A member's data, portable: export it as a `.homy` archive, import an archive made on another
//! installation or in another household.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    body::Body,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use homy_core::{
    Error, Result,
    portable::{self, DataExport, DataImport, Scope},
};
use serde::Deserialize;
use tokio_util::io::ReaderStream;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_exports, create_export))
        .routes(routes!(delete_export))
        .routes(routes!(download_export))
        .routes(routes!(export_former_space))
        .routes(routes!(list_imports, create_import))
        .layer(tower_http::add_extension::AddExtensionLayer::new(
            crate::extract::NoGuests,
        ))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewDataExport {
    /// `mine`: your own space and what you created elsewhere. `everything`: also copies of what
    /// others share with you.
    pub scope: Scope,
}

/// Your exports that haven't expired (archives are kept 7 days), newest first.
#[utoipa::path(get, path = "/portability/exports", tag = "portability",
    responses((status = 200, body = Vec<DataExport>)))]
async fn list_exports(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<DataExport>>> {
    Ok(Json(
        portable::exports(&s.db, &s.storage, a.household_id, a.user_id).await?,
    ))
}

/// Export your data. A job builds the archive; poll the list until it is ready.
#[utoipa::path(post, path = "/portability/exports", tag = "portability", request_body = NewDataExport,
    responses((status = 202, body = DataExport)))]
async fn create_export(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewDataExport>,
) -> Result<(StatusCode, Json<DataExport>)> {
    let row =
        portable::request_export(&s.db, &s.storage, a.household_id, a.user_id, input.scope).await?;
    Ok((StatusCode::ACCEPTED, Json(row)))
}

/// Delete one of your exports and its archive.
#[utoipa::path(delete, path = "/portability/exports/{id}", tag = "portability",
    params(("id" = Uuid, Path)), responses((status = 204), (status = 404)))]
async fn delete_export(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    portable::delete_export(&s.db, &s.storage, a.household_id, a.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct DownloadKey {
    /// The export's `download_key`.
    pub key: String,
}

/// Download a ready export (a zip with the `.homy` extension). The link carries its own secret, so
/// a plain link saves it; it works until the export expires.
#[utoipa::path(get, path = "/portability/exports/{id}/download", tag = "portability",
    params(("id" = Uuid, Path), DownloadKey),
    responses((status = 200, content_type = "application/zip"), (status = 404), (status = 409)))]
async fn download_export(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Query(q): Query<DownloadKey>,
) -> Result<Response> {
    let (path, name) = portable::download(&s.db, &s.storage, id, &q.key).await?;
    let file = tokio::fs::File::open(&path)
        .await
        .map_err(|_| Error::not_found("export"))?;
    let size = file.metadata().await.map_err(Error::internal)?.len();
    Ok((
        [
            (header::CONTENT_TYPE, "application/zip".to_string()),
            (header::CONTENT_LENGTH, size.to_string()),
            (header::CONTENT_DISPOSITION, super::files::attachment(&name)),
            (header::CACHE_CONTROL, "private, no-store".into()),
            (header::REFERRER_POLICY, "no-referrer".into()),
        ],
        Body::from_stream(ReaderStream::new(file)),
    )
        .into_response())
}

/// The owner exports what a former member left behind, to hand it to them.
#[utoipa::path(post, path = "/households/current/former-spaces/{id}/export", tag = "portability",
    params(("id" = Uuid, Path)), responses((status = 202, body = DataExport), (status = 403),
    (status = 404)))]
async fn export_former_space(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<DataExport>)> {
    let row = portable::request_space_export(&s.db, &s.storage, &a, id).await?;
    Ok((StatusCode::ACCEPTED, Json(row)))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewDataImport {
    /// A complete upload of the `.homy` archive (`POST /uploads`).
    pub upload_id: Uuid,
    /// `mine` (your own space) or `family` (the household's, owners and admins).
    pub target: String,
}

/// Your imports, newest first, with what each one brought in.
#[utoipa::path(get, path = "/portability/imports", tag = "portability",
    responses((status = 200, body = Vec<DataImport>)))]
async fn list_imports(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<DataImport>>> {
    Ok(Json(
        portable::imports(&s.db, a.household_id, a.user_id).await?,
    ))
}

/// Import an uploaded archive. A job does the work; poll the list for its summary.
#[utoipa::path(post, path = "/portability/imports", tag = "portability", request_body = NewDataImport,
    responses((status = 202, body = DataImport), (status = 400), (status = 403)))]
async fn create_import(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewDataImport>,
) -> Result<(StatusCode, Json<DataImport>)> {
    let row =
        portable::request_import(&s.db, &s.storage, &a, input.upload_id, &input.target).await?;
    Ok((StatusCode::ACCEPTED, Json(row)))
}
