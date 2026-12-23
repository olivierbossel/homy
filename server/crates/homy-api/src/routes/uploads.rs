//! Resumable uploads: open one with the file's size and SHA-256, send chunks at the offset the
//! server has reached (`Upload-Offset`), then hand it to the endpoint that takes it (a phone
//! asset, `POST /devices/{id}/assets`).

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
};
use homy_core::{
    Error, Result, files,
    uploads::{self, NewUpload, Upload},
};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(create_upload))
        .routes(routes!(get_upload, send_chunk, cancel_upload))
        .layer(DefaultBodyLimit::max(uploads::MAX_CHUNK + 64 * 1024))
        // The rest of a file in one request: no body limit, the upload's size bounds it.
        .merge(
            OpenApiRouter::new()
                .routes(routes!(send_rest))
                .layer(DefaultBodyLimit::disable()),
        )
        .layer(tower_http::add_extension::AddExtensionLayer::new(
            crate::extract::NoGuests,
        ))
}

/// Open an upload. Videos can be up to `HOMY_MAX_VIDEO_MB`, `.homy` archives up to
/// `HOMY_MAX_IMPORT_MB`, other files `HOMY_MAX_UPLOAD_MB`.
#[utoipa::path(post, path = "/uploads", tag = "uploads", request_body = NewUpload,
    responses((status = 201, body = Upload)))]
async fn create_upload(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewUpload>,
) -> Result<(StatusCode, Json<Upload>)> {
    let mime = files::guess_mime(&input.filename, input.mime.as_deref());
    let max = if homy_core::portable::is_archive(&input.filename) {
        s.config.max_import_bytes
    } else if homy_core::video::is_video(&mime) {
        s.config.max_video_bytes
    } else {
        s.config.max_upload_bytes
    };
    let up = uploads::create(
        &s.db,
        &s.storage,
        a.household_id,
        a.user_id,
        input,
        max as u64,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(up)))
}

/// Where an upload stands: send the next chunk at its `offset`.
#[utoipa::path(get, path = "/uploads/{id}", tag = "uploads",
    responses((status = 200, body = Upload), (status = 404)))]
async fn get_upload(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Upload>> {
    Ok(Json(
        uploads::get(&s.db, a.household_id, a.user_id, id).await?,
    ))
}

/// Send a chunk (at most 16 MB) of the file, starting at `Upload-Offset`. A chunk at another
/// offset than the upload's is refused with 409: ask where it stands and go on from there.
#[utoipa::path(patch, path = "/uploads/{id}", tag = "uploads",
    params(("Upload-Offset" = i64, Header, description = "Where this chunk starts")),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"),
    responses((status = 200, body = Upload), (status = 409)))]
async fn send_chunk(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Upload>> {
    let offset = upload_offset(&headers)?;
    Ok(Json(
        uploads::append(
            &s.db,
            &s.storage,
            a.household_id,
            a.user_id,
            id,
            offset,
            body,
        )
        .await?,
    ))
}

/// Send the rest of the file in one request, starting at `Upload-Offset` (what iOS sends from a
/// background session). It is written as it comes; a cut request keeps what arrived, so ask where
/// the upload stands and go on. Bytes the upload already has are skipped.
#[utoipa::path(put, path = "/uploads/{id}/rest", tag = "uploads",
    params(("Upload-Offset" = i64, Header, description = "Where the request's bytes start")),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"),
    responses((status = 200, body = Upload), (status = 409)))]
async fn send_rest(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    body: axum::body::Body,
) -> Result<Json<Upload>> {
    let offset = upload_offset(&headers)?;
    Ok(Json(
        uploads::append_stream(
            &s.db,
            &s.storage,
            a.household_id,
            a.user_id,
            id,
            offset,
            body.into_data_stream(),
        )
        .await?,
    ))
}

fn upload_offset(headers: &HeaderMap) -> Result<i64> {
    headers
        .get("upload-offset")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|o| *o >= 0)
        .ok_or_else(|| Error::validation("Upload-Offset must be where the bytes start"))
}

/// Cancel an upload.
#[utoipa::path(delete, path = "/uploads/{id}", tag = "uploads",
    responses((status = 204), (status = 404)))]
async fn cancel_upload(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    uploads::cancel(&s.db, &s.storage, a.household_id, a.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
