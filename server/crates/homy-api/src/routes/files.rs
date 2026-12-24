//! The Files view: the household's files as folders, folders and selections as ZIP downloads,
//! and thumbnails.

use crate::routes::apps::documents::file_response;
use crate::{extract::Auth, state::AppState};
use async_zip::{Compression, ZipEntryBuilder, base::write::ZipFileWriter};
use axum::{
    Json,
    body::Body,
    extract::{Path, Query, State},
    http::header,
    response::{IntoResponse, Response},
};
use homy_core::{
    Error, Result, files,
    files_view::{self, FileKind, Tree},
    photos,
};
use serde::Deserialize;
use std::collections::HashSet;
use tokio_util::io::ReaderStream;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(files_tree))
        .routes(routes!(files_zip, files_zip_selection))
        .routes(routes!(files_download))
        .routes(routes!(files_thumbnail))
        // Guests only see what is shared with them in each app, not the household's files.
        .layer(tower_http::add_extension::AddExtensionLayer::new(
            crate::extract::NoGuests,
        ))
}

#[derive(Deserialize, IntoParams)]
struct PathParams {
    /// A folder, like `shared/Photos/2026`; empty for the top.
    path: Option<String>,
}

/// A folder of the Files view: its sub-folders and files.
#[utoipa::path(get, path = "/files/tree", tag = "files", params(PathParams),
    responses((status = 200, body = Tree), (status = 404)))]
async fn files_tree(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<PathParams>,
) -> Result<Json<Tree>> {
    let path = files_view::split_path(p.path.as_deref().unwrap_or(""))?;
    let entries = files_view::entries(&s.db, &a.viewer(), a.apps).await?;
    Ok(Json(files_view::tree(&entries, &path)?))
}

#[derive(Deserialize, IntoParams)]
struct DownloadParams {
    /// Send as an attachment rather than inline.
    download: Option<bool>,
}

/// One file of the Files view.
#[utoipa::path(get, path = "/files/{id}/content", tag = "files", params(DownloadParams),
    responses((status = 200, description = "File bytes", content_type = "application/octet-stream"),
        (status = 404)))]
async fn files_download(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(p): Query<DownloadParams>,
) -> Result<Response> {
    let entries = files_view::entries(&s.db, &a.viewer(), a.apps).await?;
    let entry = entries
        .iter()
        .find(|e| e.file_id == id)
        .ok_or_else(|| Error::not_found("file"))?;
    let mut f = files::content(&s.db, &s.storage, a.household_id, id).await?;
    f.filename = entry.path.last().cloned().unwrap_or(f.filename);
    Ok(file_response(f, p.download.unwrap_or(false)))
}

/// A small JPEG of a file: a photo's thumbnail (a video's poster), or an image scaled down.
/// 404 when there is none (yet): the app shows an icon instead.
#[utoipa::path(get, path = "/files/{id}/thumbnail", tag = "files",
    responses((status = 200, description = "Image bytes", content_type = "image/jpeg"),
        (status = 404)))]
async fn files_thumbnail(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Response> {
    let viewer = a.viewer();
    let entries = files_view::entries(&s.db, &viewer, a.apps).await?;
    let entry = entries
        .iter()
        .find(|e| e.file_id == id && e.has_thumb)
        .ok_or_else(|| Error::not_found("thumbnail"))?;
    let thumb: Vec<u8> = if entry.kind == FileKind::Photo {
        let (f, fixed) = photos::content(
            &s.db,
            &s.storage,
            &viewer,
            entry.item_id,
            photos::Rendition::Thumbnail,
        )
        .await?;
        if !fixed {
            // Still being made: the icon until it is.
            return Err(Error::not_found("thumbnail"));
        }
        f.bytes.to_vec()
    } else {
        let f = files::content(&s.db, &s.storage, a.household_id, id).await?;
        tokio::task::spawn_blocking(move || files_view::scale_down(&f.bytes, &f.mime))
            .await
            .map_err(Error::internal)?
            .ok_or_else(|| Error::not_found("thumbnail"))?
    };
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::CACHE_CONTROL, "private, max-age=86400"),
        ],
        thumb,
    )
        .into_response())
}

/// A folder and everything in it as a ZIP, streamed. Encrypted files are decrypted. A file that
/// can't be read (its storage is down) is left out and named in `Missing files.txt`.
#[utoipa::path(get, path = "/files/zip", tag = "files", params(PathParams),
    responses((status = 200, description = "ZIP archive", content_type = "application/zip"),
        (status = 404)))]
async fn files_zip(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<PathParams>,
) -> Result<Response> {
    let path = files_view::split_path(p.path.as_deref().unwrap_or(""))?;
    let all = files_view::entries(&s.db, &a.viewer(), a.apps).await?;
    let inside: Vec<(Uuid, String)> = files_view::under(&all, &path)
        .into_iter()
        .map(|e| {
            // Names inside the archive start at the folder itself: `2026/12/IMG_1.jpg`.
            let from = path.len().saturating_sub(1);
            (e.file_id, e.path[from..].join("/"))
        })
        .collect();
    if inside.is_empty() {
        return Err(Error::not_found("folder"));
    }
    let name = format!("{}.zip", path.last().map(String::as_str).unwrap_or("Homy"));
    Ok(zip_response(&s, a.household_id, inside, &name))
}

#[derive(Deserialize, ToSchema)]
pub struct ZipSelection {
    /// Files and folders, like `shared/Photos/2026/12/a.jpg` or `shared/Documents/Taxes`.
    pub paths: Vec<String>,
}

/// Several files and folders as one ZIP, streamed. Entry names start at each item's own name.
/// One item is named after itself; several after the folder of the first.
#[utoipa::path(post, path = "/files/zip", tag = "files", request_body = ZipSelection,
    responses((status = 200, description = "ZIP archive", content_type = "application/zip"),
        (status = 400), (status = 404)))]
async fn files_zip_selection(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<ZipSelection>,
) -> Result<Response> {
    if input.paths.is_empty() {
        return Err(Error::validation("Pick at least one file or folder."));
    }
    let all = files_view::entries(&s.db, &a.viewer(), a.apps).await?;
    let mut inside: Vec<(Uuid, String)> = Vec::new();
    let mut seen = HashSet::new();
    let mut picked = Vec::new();
    for p in &input.paths {
        let path = files_view::split_path(p)?;
        if path.is_empty() {
            return Err(Error::validation("Pick files or folders, not the top."));
        }
        let from = path.len() - 1;
        let mut found = false;
        for e in all
            .iter()
            .filter(|e| e.path.len() >= path.len() && e.path[..path.len()] == path[..])
        {
            found = true;
            if seen.insert(&e.path) {
                inside.push((e.file_id, e.path[from..].join("/")));
            }
        }
        if !found {
            return Err(Error::not_found("file"));
        }
        picked.push(path);
    }
    let first = &picked[0];
    let name = if picked.len() == 1 {
        let last = first.last().cloned().unwrap_or_default();
        let is_file = all.iter().any(|e| &e.path == first);
        match last.rsplit_once('.') {
            Some((stem, _)) if is_file && !stem.is_empty() => stem.to_string(),
            _ => last,
        }
    } else if first.len() > 1 {
        first[first.len() - 2].clone()
    } else {
        "Homy".into()
    };
    Ok(zip_response(
        &s,
        a.household_id,
        inside,
        &format!("{name}.zip"),
    ))
}

/// Stream files (ids and their names in the archive) as a ZIP named `name`.
fn zip_response(
    s: &AppState,
    household: Uuid,
    inside: Vec<(Uuid, String)>,
    name: &str,
) -> Response {
    let (writer, reader) = tokio::io::duplex(256 * 1024);
    let (db, storage) = (s.db.clone(), s.storage.clone());
    tokio::spawn(async move {
        let mut zip = ZipFileWriter::with_tokio(writer);
        let mut missing = Vec::new();
        for (id, entry_name) in inside {
            let bytes = match files::content(&db, &storage, household, id).await {
                Ok(f) => f.bytes,
                Err(e) => {
                    tracing::warn!(file = %id, error = %e, "zip: file left out");
                    missing.push(entry_name);
                    continue;
                }
            };
            let entry = ZipEntryBuilder::new(entry_name.into(), Compression::Stored);
            if let Err(e) = zip.write_entry_whole(entry, &bytes).await {
                // The client went away.
                tracing::debug!(error = %e, "zip stream closed");
                return;
            }
        }
        if !missing.is_empty() {
            let text = format!(
                "These files couldn't be read when the archive was made (their storage was \
                 unreachable):\n\n{}\n",
                missing.join("\n")
            );
            let entry =
                ZipEntryBuilder::new("Missing files.txt".to_string().into(), Compression::Stored);
            if zip.write_entry_whole(entry, text.as_bytes()).await.is_err() {
                return;
            }
        }
        if let Err(e) = zip.close().await {
            tracing::debug!(error = %e, "zip stream closed");
        }
    });

    (
        [
            (header::CONTENT_TYPE, "application/zip".to_string()),
            (header::CONTENT_DISPOSITION, attachment(name)),
            (header::CACHE_CONTROL, "private, no-store".into()),
        ],
        Body::from_stream(ReaderStream::new(reader)),
    )
        .into_response()
}

/// `attachment` with an ASCII fallback and the UTF-8 name (RFC 6266).
pub(crate) fn attachment(name: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|c| {
            if (c.is_ascii_graphic() && c != '"' && c != '\\') || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let encoded: String = name
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}
