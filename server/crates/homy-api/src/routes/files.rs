//! The Files view: the household's files as folders, folders and selections as ZIP downloads,
//! thumbnails, and the changes members make there (new folders, renames, moves and copies,
//! uploads, the Trash, ZIP archives).

use crate::routes::apps::documents::file_response;
use crate::routes::upload::{ContentForm, PictureEdit, save_content};
use crate::{extract::Auth, state::AppState};
use async_zip::{Compression, ZipEntryBuilder, base::write::ZipFileWriter};
use axum::{
    Json,
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use homy_core::{
    Error, Result, files,
    files_edit::{self, FileVersions, Saved, Target},
    files_find::{self, Favorite, FilesSearchQuery, FilesSearchResults},
    files_ops::{self, Conflict, Ctx, Done, Outcome, TrashItem},
    files_share::{self, LinksOf, NewShare, ShareLink, UpdateShare},
    files_view::{self, FileKind, Tree, TreeFile},
    image_edit, photos,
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
        .routes(routes!(files_mkdir))
        .routes(routes!(files_rename))
        .routes(routes!(files_transfer))
        .routes(routes!(files_delete))
        .routes(routes!(files_trash, files_empty_trash))
        .routes(routes!(files_restore))
        .routes(routes!(files_purge))
        .routes(routes!(files_compress))
        .routes(routes!(files_extract))
        .routes(routes!(files_search))
        .routes(routes!(files_favorites, files_add_favorite))
        .routes(routes!(files_remove_favorite))
        .routes(routes!(files_recents, files_touch))
        .routes(routes!(files_shares, files_share))
        .routes(routes!(files_update_share, files_revoke_share))
        .routes(routes!(files_decide_share))
        .routes(routes!(files_app_passwords, files_create_app_password))
        .routes(routes!(files_revoke_app_password))
        .routes(routes!(files_item_versions))
        .routes(routes!(files_item_picture))
        .routes(routes!(files_item_version_content))
        .routes(routes!(files_item_version_restore))
        .merge(
            OpenApiRouter::new()
                .routes(routes!(files_upload))
                .routes(routes!(files_item_save))
                // The handler enforces `HOMY_MAX_UPLOAD_MB` itself.
                .layer(DefaultBodyLimit::disable()),
        )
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

/// A folder of the Files view: its sub-folders and files. The top lists the Files area of each
/// space the member selected; any other folder they can see opens by its path.
#[utoipa::path(get, path = "/files/tree", tag = "files", params(PathParams),
    responses((status = 200, body = Tree), (status = 404)))]
async fn files_tree(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<PathParams>,
) -> Result<Json<Tree>> {
    let path = files_view::split_path(p.path.as_deref().unwrap_or(""))?;
    let index = files_view::index(&s.db, &a.viewer(), a.apps).await?;
    Ok(Json(if path.is_empty() {
        index.home(&a.viewer())
    } else {
        index.tree(&path)?
    }))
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
    let mut r = file_response(f, p.download.unwrap_or(false));
    // A change makes another file id: what this one holds stays.
    r.headers_mut().insert(
        header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("private, max-age=3600"),
    );
    Ok(r)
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
    thumbnail_of(&s, &viewer, entry).await
}

/// The thumbnail of a file that has one, as a JPEG response.
pub(crate) async fn thumbnail_of(
    s: &AppState,
    viewer: &homy_core::spaces::Viewer,
    entry: &files_view::Entry,
) -> Result<Response> {
    if !entry.has_thumb {
        return Err(Error::not_found("thumbnail"));
    }
    let thumb: Vec<u8> = if entry.kind == FileKind::Photo {
        let (f, fixed) = photos::content(
            &s.db,
            &s.storage,
            viewer,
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
        let f = files::content(&s.db, &s.storage, viewer.household_id, entry.file_id).await?;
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

/// A folder and everything in it as a ZIP, streamed; without a path, the Files area of the spaces
/// the member selected. Encrypted files are decrypted. A file that can't be read (its storage is
/// down) is left out and named in `Missing files.txt`.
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
    let viewer = a.viewer();
    let inside: Vec<(Uuid, String)> = files_view::under(&all, &path)
        .into_iter()
        .filter(|e| !path.is_empty() || (e.kind == FileKind::File && viewer.shows(e.space_id)))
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
    Ok(zip_response(&s, a.household_id, inside, &name, false))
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
        false,
    ))
}

/// Stream files (ids and their names in the archive) as a ZIP named `name`.
pub(crate) fn zip_response(
    s: &AppState,
    household: Uuid,
    inside: Vec<(Uuid, String)>,
    name: &str,
    strip_location: bool,
) -> Response {
    let (writer, reader) = tokio::io::duplex(256 * 1024);
    let (db, storage) = (s.db.clone(), s.storage.clone());
    homy_logs::spawn(async move {
        let mut zip = ZipFileWriter::with_tokio(writer);
        let mut missing = Vec::new();
        for (id, entry_name) in inside {
            let read = match files::content(&db, &storage, household, id).await {
                Ok(f) if strip_location => photos::shared::without_location(f).await,
                read => read,
            };
            let bytes = match read {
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
                "These files couldn't be read or prepared when the archive was made:\n\n{}\n",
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

fn ctx<'a>(s: &'a AppState, a: &Auth, viewer: &'a homy_core::spaces::Viewer) -> Ctx<'a> {
    Ctx {
        db: &s.db,
        storage: &s.storage,
        viewer,
        apps: a.apps,
    }
}

#[derive(Deserialize, ToSchema)]
pub struct NewFilesFolder {
    /// The folder to make it in.
    pub parent: String,
    pub name: String,
}

/// Make a folder: a Files folder, a Documents folder or an album, by where it is made.
#[utoipa::path(post, path = "/files/folders", tag = "files", request_body = NewFilesFolder,
    responses((status = 201, body = Outcome), (status = 403), (status = 404), (status = 409)))]
async fn files_mkdir(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewFilesFolder>,
) -> Result<(StatusCode, Json<Outcome>)> {
    let v = a.viewer();
    let out = files_ops::mkdir(&ctx(&s, &a, &v), &input.parent, &input.name).await?;
    Ok((StatusCode::CREATED, Json(out)))
}

#[derive(Deserialize, ToSchema)]
pub struct FilesRename {
    pub path: String,
    pub name: String,
}

/// Rename a file or folder. Photos and Inbox files keep their names.
#[utoipa::path(post, path = "/files/rename", tag = "files", request_body = FilesRename,
    responses((status = 200, body = Outcome), (status = 400), (status = 403), (status = 409)))]
async fn files_rename(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<FilesRename>,
) -> Result<Json<Outcome>> {
    let v = a.viewer();
    Ok(Json(
        files_ops::rename(&ctx(&s, &a, &v), &input.path, &input.name).await?,
    ))
}

#[derive(Deserialize, ToSchema)]
pub struct FilesTransfer {
    pub paths: Vec<String>,
    /// The folder to put them in.
    pub target: String,
    /// Copy instead of moving.
    #[serde(default)]
    pub copy: bool,
    #[serde(default)]
    pub conflict: Conflict,
}

/// Move or copy files and folders. What they become follows the target folder: a photo in
/// Documents becomes a document, a document in Files a plain file. With `conflict: ask`, names
/// already taken come back in `conflicts` and nothing is done.
#[utoipa::path(post, path = "/files/transfer", tag = "files", request_body = FilesTransfer,
    responses((status = 200, body = Outcome), (status = 400), (status = 403), (status = 404)))]
async fn files_transfer(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<FilesTransfer>,
) -> Result<Json<Outcome>> {
    let v = a.viewer();
    Ok(Json(
        files_ops::transfer(
            &ctx(&s, &a, &v),
            &input.paths,
            &input.target,
            input.copy,
            input.conflict,
        )
        .await?,
    ))
}

#[derive(Deserialize, ToSchema)]
pub struct FilesPaths {
    pub paths: Vec<String>,
}

/// Put files and folders in the Trash.
#[utoipa::path(post, path = "/files/delete", tag = "files", request_body = FilesPaths,
    responses((status = 200, body = Outcome), (status = 400), (status = 403), (status = 404)))]
async fn files_delete(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<FilesPaths>,
) -> Result<Json<Outcome>> {
    let v = a.viewer();
    Ok(Json(
        files_ops::delete(&ctx(&s, &a, &v), &input.paths).await?,
    ))
}

/// What is in the Trash, in the spaces the member selected and may edit. Items go for good after 30 days.
#[utoipa::path(get, path = "/files/trash", tag = "files",
    responses((status = 200, body = Vec<TrashItem>)))]
async fn files_trash(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<TrashItem>>> {
    let v = a.viewer();
    Ok(Json(files_ops::trash(&ctx(&s, &a, &v)).await?))
}

/// Empty the Trash: what the member's Trash lists.
#[utoipa::path(delete, path = "/files/trash", tag = "files",
    responses((status = 204)))]
async fn files_empty_trash(State(s): State<AppState>, a: Auth) -> Result<StatusCode> {
    let v = a.viewer();
    files_ops::empty_trash(&ctx(&s, &a, &v)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct TrashIds {
    pub ids: Vec<Uuid>,
}

/// Bring items back from the Trash.
#[utoipa::path(post, path = "/files/trash/restore", tag = "files", request_body = TrashIds,
    responses((status = 200, body = Outcome), (status = 404)))]
async fn files_restore(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<TrashIds>,
) -> Result<Json<Outcome>> {
    let v = a.viewer();
    Ok(Json(
        files_ops::restore(&ctx(&s, &a, &v), &input.ids).await?,
    ))
}

/// Delete items in the Trash for good.
#[utoipa::path(post, path = "/files/trash/purge", tag = "files", request_body = TrashIds,
    responses((status = 204), (status = 404)))]
async fn files_purge(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<TrashIds>,
) -> Result<StatusCode> {
    let v = a.viewer();
    files_ops::purge(&ctx(&s, &a, &v), &input.ids).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct FilesCompress {
    pub paths: Vec<String>,
    /// A Files folder to put the ZIP file in.
    pub target: String,
    /// Its name, without `.zip`.
    pub name: String,
}

/// Pack files and folders into a ZIP file in the Files area.
#[utoipa::path(post, path = "/files/compress", tag = "files", request_body = FilesCompress,
    responses((status = 201, body = Outcome), (status = 400), (status = 403)))]
async fn files_compress(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<FilesCompress>,
) -> Result<(StatusCode, Json<Outcome>)> {
    let v = a.viewer();
    let out =
        files_ops::compress(&ctx(&s, &a, &v), &input.paths, &input.target, &input.name).await?;
    Ok((StatusCode::CREATED, Json(out)))
}

#[derive(Deserialize, ToSchema)]
pub struct FilesExtract {
    /// A ZIP file of the Files area.
    pub path: String,
}

/// Unpack a ZIP file of the Files area into a folder next to it.
#[utoipa::path(post, path = "/files/extract", tag = "files", request_body = FilesExtract,
    responses((status = 201, body = Outcome), (status = 400), (status = 403)))]
async fn files_extract(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<FilesExtract>,
) -> Result<(StatusCode, Json<Outcome>)> {
    let v = a.viewer();
    let out = files_ops::extract(&ctx(&s, &a, &v), &input.path).await?;
    Ok((StatusCode::CREATED, Json(out)))
}

/// Upload form: `file`, `path` (the folder), optional `relative` (`a/b/name.txt` makes the
/// folders `a` and `b`), optional `conflict`.
#[derive(ToSchema)]
#[allow(dead_code)]
struct FilesUploadForm {
    #[schema(format = Binary, content_media_type = "application/octet-stream")]
    file: String,
    path: String,
    relative: Option<String>,
    conflict: Option<Conflict>,
}

/// Upload a file into a folder. What it becomes follows the folder: a photo in Photos, a
/// document in Documents, a plain file in Files. 409 when the name is taken and `conflict` is
/// `ask` (the default); `null` when skipped.
#[utoipa::path(post, path = "/files/upload", tag = "files",
    request_body(content = FilesUploadForm, content_type = "multipart/form-data"),
    responses((status = 201, body = Option<Done>), (status = 400), (status = 403),
        (status = 409)))]
async fn files_upload(
    State(s): State<AppState>,
    a: Auth,
    form: Multipart,
) -> Result<(StatusCode, Json<Option<Done>>)> {
    let up = crate::routes::upload::read(form, s.config.max_upload_bytes).await?;
    let path = up
        .field("path")
        .ok_or_else(|| Error::validation("path is required"))?;
    let relative = up.field("relative").unwrap_or_else(|| up.filename.clone());
    let conflict = match up.field("conflict").as_deref() {
        None | Some("ask") => Conflict::Ask,
        Some("keep_both") => Conflict::KeepBoth,
        Some("replace") => Conflict::Replace,
        Some("skip") => Conflict::Skip,
        Some(_) => {
            return Err(Error::validation(
                "conflict must be ask, keep_both, replace or skip",
            ));
        }
    };
    let v = a.viewer();
    let done = files_ops::upload(
        &ctx(&s, &a, &v),
        &path,
        &relative,
        up.mime.as_deref(),
        up.bytes,
        conflict,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(done)))
}

/// Files and folders of the Files area whose name holds every word, best first.
#[utoipa::path(get, path = "/files/search", tag = "files", params(FilesSearchQuery),
    responses((status = 200, body = FilesSearchResults), (status = 404)))]
async fn files_search(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<FilesSearchQuery>,
) -> Result<Json<FilesSearchResults>> {
    let v = a.viewer();
    Ok(Json(files_find::search(&ctx(&s, &a, &v), q).await?))
}

/// The member's pinned files and folders, where they are now.
#[utoipa::path(get, path = "/files/favorites", tag = "files",
    responses((status = 200, body = Vec<Favorite>)))]
async fn files_favorites(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Favorite>>> {
    let v = a.viewer();
    Ok(Json(files_find::favorites(&ctx(&s, &a, &v)).await?))
}

#[derive(Deserialize, ToSchema)]
pub struct FilesPath {
    pub path: String,
}

/// Pin a file or folder; it stays pinned when it moves.
#[utoipa::path(post, path = "/files/favorites", tag = "files", request_body = FilesPath,
    responses((status = 200, body = Vec<Favorite>), (status = 404)))]
async fn files_add_favorite(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<FilesPath>,
) -> Result<Json<Vec<Favorite>>> {
    let v = a.viewer();
    Ok(Json(
        files_find::add_favorite(&ctx(&s, &a, &v), &input.path).await?,
    ))
}

/// Unpin a favorite.
#[utoipa::path(delete, path = "/files/favorites/{id}", tag = "files",
    responses((status = 200, body = Vec<Favorite>)))]
async fn files_remove_favorite(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Favorite>>> {
    let v = a.viewer();
    Ok(Json(
        files_find::remove_favorite(&ctx(&s, &a, &v), id).await?,
    ))
}

/// The files the member opened or added lately, newest first.
#[utoipa::path(get, path = "/files/recent", tag = "files",
    responses((status = 200, body = Vec<TreeFile>)))]
async fn files_recents(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<TreeFile>>> {
    let v = a.viewer();
    Ok(Json(files_find::recents(&ctx(&s, &a, &v)).await?))
}

/// Remember that the member opened a file.
#[utoipa::path(post, path = "/files/recent", tag = "files", request_body = FilesPath,
    responses((status = 204), (status = 404)))]
async fn files_touch(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<FilesPath>,
) -> Result<StatusCode> {
    let v = a.viewer();
    files_find::touch(&ctx(&s, &a, &v), &input.path).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, IntoParams)]
struct SharesParams {
    /// Only the links of this file or folder.
    path: Option<String>,
    /// Only the links of this album.
    album_id: Option<Uuid>,
    /// Only the links of this document.
    document_id: Option<Uuid>,
    /// Only the links of this folder of Documents.
    folder_id: Option<Uuid>,
    /// Every link of the household (managers).
    all: Option<bool>,
}

/// The member's share links (a manager's: everyone's, with `all`).
#[utoipa::path(get, path = "/files/shares", tag = "files", params(SharesParams),
    responses((status = 200, body = Vec<ShareLink>), (status = 404)))]
async fn files_shares(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<SharesParams>,
) -> Result<Json<Vec<ShareLink>>> {
    Ok(Json(
        files_share::list(
            &s.db,
            s.storage.key(),
            &a,
            s.public_url().as_deref(),
            LinksOf {
                path: p.path.as_deref(),
                album: p.album_id,
                document: p.document_id,
                folder: p.folder_id,
            },
            p.all.unwrap_or(false),
        )
        .await?,
    ))
}

/// Make a link anyone can open to see a file or a folder.
#[utoipa::path(post, path = "/files/shares", tag = "files", request_body = NewShare,
    responses((status = 201, body = ShareLink), (status = 400), (status = 404)))]
async fn files_share(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewShare>,
) -> Result<(StatusCode, Json<ShareLink>)> {
    let link =
        files_share::create(&s.db, s.storage.key(), &a, s.public_url().as_deref(), input).await?;
    Ok((StatusCode::CREATED, Json(link)))
}

/// Change a link without changing its address (its creator, or a manager).
#[utoipa::path(patch, path = "/files/shares/{id}", tag = "files", request_body = UpdateShare,
    responses((status = 200, body = ShareLink), (status = 400), (status = 403), (status = 404)))]
async fn files_update_share(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateShare>,
) -> Result<Json<ShareLink>> {
    let url = s.public_url();
    Ok(Json(
        files_share::update(&s.db, s.storage.key(), &a, url.as_deref(), id, input).await?,
    ))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RevokeParams {
    /// Delete a link that doesn't work any more, instead of stopping it.
    pub forever: Option<bool>,
}

/// Stop a link, or delete one that is over (its creator, or a manager).
#[utoipa::path(delete, path = "/files/shares/{id}", tag = "files", params(RevokeParams),
    responses((status = 204), (status = 404), (status = 409)))]
async fn files_revoke_share(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(p): Query<RevokeParams>,
) -> Result<StatusCode> {
    if p.forever.unwrap_or(false) {
        files_share::forget(&s.db, s.storage.key(), &a, id).await?;
    } else {
        files_share::revoke(&s.db, &a, id).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct ShareDecision {
    /// `true` lets the child's link work.
    pub approve: bool,
}

/// A guardian lets a child's link work, or refuses it.
#[utoipa::path(post, path = "/files/shares/{id}/decision", tag = "files",
    request_body = ShareDecision, responses((status = 204), (status = 403), (status = 404)))]
async fn files_decide_share(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(d): Json<ShareDecision>,
) -> Result<StatusCode> {
    files_share::decide(&s.db, &a, id, d.approve).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// My app passwords, to mount Files on a computer (WebDAV); the same as calendar and contacts
/// sync use. Without their secrets.
#[utoipa::path(get, path = "/files/app-passwords", tag = "files",
    responses((status = 200, body = Vec<homy_core::auth::ApiToken>)))]
async fn files_app_passwords(
    State(s): State<AppState>,
    a: Auth,
) -> Result<Json<Vec<homy_core::auth::ApiToken>>> {
    Ok(Json(homy_core::auth::list_app_passwords(&s.db, &a).await?))
}

#[derive(Deserialize, ToSchema)]
pub struct NewFilesAppPassword {
    /// Which computer it is for, e.g. "Ana's MacBook".
    pub name: String,
}

/// Create an app password: sign in to WebDAV with your email and it. Shown once.
#[utoipa::path(post, path = "/files/app-passwords", tag = "files",
    request_body = NewFilesAppPassword,
    responses((status = 201, body = homy_core::auth::CreatedApiToken)))]
async fn files_create_app_password(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewFilesAppPassword>,
) -> Result<(StatusCode, Json<homy_core::auth::CreatedApiToken>)> {
    let t = homy_core::auth::create_app_password(&s.db, &a, &input.name).await?;
    Ok((StatusCode::CREATED, Json(t)))
}

#[utoipa::path(delete, path = "/files/app-passwords/{id}", tag = "files",
    responses((status = 204), (status = 404)))]
async fn files_revoke_app_password(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    homy_core::auth::revoke_app_password(&s.db, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Replace the content of a file; what it was becomes an earlier version. 409 (`changed`) when it
/// has another content than the one the change started from.
#[utoipa::path(put, path = "/files/items/{id}/content", tag = "files",
    request_body(content = ContentForm, content_type = "multipart/form-data"),
    responses((status = 200, body = Saved), (status = 403), (status = 404), (status = 409)))]
async fn files_item_save(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    form: Multipart,
) -> Result<Json<Saved>> {
    let saved = save_content(&s, &a.viewer(), Target::File(id), form).await?;
    Ok(Json(saved))
}

/// Where a copy goes, besides the edit.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct PictureParams {
    /// The folder of the copy.
    folder: Option<String>,
}

/// Edit a picture, in place or as another file.
#[utoipa::path(post, path = "/files/items/{id}/picture", tag = "files", params(PictureParams),
    request_body = PictureEdit,
    responses((status = 200, body = Option<Saved>), (status = 400), (status = 403),
        (status = 404), (status = 409)))]
async fn files_item_picture(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(q): Query<PictureParams>,
    Json(p): Json<PictureEdit>,
) -> Result<Json<Option<Saved>>> {
    let v = a.viewer();
    let Some(name) = p.copy_as else {
        let done = image_edit::save(&s.db, &s.storage, &v, Target::File(id), p.base, p.edit);
        return Ok(Json(Some(done.await?)));
    };
    let (name, mime, bytes) =
        image_edit::render(&s.db, &s.storage, &v, Target::File(id), Some(&name), p.edit).await?;
    let folder = q
        .folder
        .ok_or_else(|| Error::validation("folder is required"))?;
    let c = ctx(&s, &a, &v);
    files_ops::upload(&c, &folder, &name, Some(mime), bytes, Conflict::KeepBoth).await?;
    Ok(Json(None))
}

/// The current content of a file and its earlier versions.
#[utoipa::path(get, path = "/files/items/{id}/versions", tag = "files",
    responses((status = 200, body = FileVersions), (status = 403), (status = 404)))]
async fn files_item_versions(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<FileVersions>> {
    let v = a.viewer();
    Ok(Json(
        files_edit::versions(&s.db, &v, Target::File(id)).await?,
    ))
}

/// The content of an earlier version.
#[utoipa::path(get, path = "/files/items/{id}/versions/{version}/content", tag = "files",
    responses((status = 200, description = "File bytes", content_type = "application/octet-stream"),
        (status = 404)))]
async fn files_item_version_content(
    State(s): State<AppState>,
    a: Auth,
    Path((id, version)): Path<(Uuid, Uuid)>,
) -> Result<Response> {
    let v = a.viewer();
    let f = files_edit::version_content(&s.db, &s.storage, &v, Target::File(id), version).await?;
    Ok(file_response(f, false))
}

/// Put an earlier version back; the current content becomes a version.
#[utoipa::path(post, path = "/files/items/{id}/versions/{version}/restore", tag = "files",
    responses((status = 200, body = Saved), (status = 403), (status = 404)))]
async fn files_item_version_restore(
    State(s): State<AppState>,
    a: Auth,
    Path((id, version)): Path<(Uuid, Uuid)>,
) -> Result<Json<Saved>> {
    let v = a.viewer();
    let saved = files_edit::restore(&s.db, &s.storage, &v, Target::File(id), version).await?;
    Ok(Json(saved))
}
