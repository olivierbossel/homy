//! Sending share links by email, and share links as visitors open them: no account, only the link's token (and, for a link with a
//! password, the grant `unlock` gives). Everything is resolved inside the shared item.

use crate::extract::Auth;
use crate::routes::apps::documents::file_response;
use crate::routes::apps::photos::{parse_range, photo_response, range_response, read_media};
use crate::routes::files::{thumbnail_of, zip_response};
use crate::routes::upload::{self, ContentForm, PictureEdit, edit_picture, save_content};
use crate::state::AppState;
use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
};
use chrono::{DateTime, Utc};
use homy_core::{
    Error, Result, files,
    files_edit::Saved,
    files_share::{self, Opened, OpenedAlbum, Visit},
    files_view,
    photos::{
        Rendition, STREAM_CHUNK,
        shared::{self, SharedAlbum, VisitorFile},
    },
    share_mail::{self, ShareEmail, ShareWays},
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(share_ways))
        .routes(routes!(share_email))
        .routes(routes!(share_info))
        .routes(routes!(share_unlock))
        .routes(routes!(share_tree))
        .routes(routes!(share_content))
        .routes(routes!(share_thumbnail))
        .routes(routes!(share_zip))
        .routes(routes!(share_picture))
        .routes(routes!(share_rename))
        .routes(routes!(share_delete))
        .routes(routes!(share_album))
        .routes(routes!(share_photo_thumbnail))
        .routes(routes!(share_photo_file))
        .routes(routes!(share_photo_video))
        .merge(
            OpenApiRouter::new()
                .routes(routes!(share_add_photo))
                .routes(routes!(share_save))
                .routes(routes!(share_add_file))
                // The handler enforces the limits itself.
                .layer(DefaultBodyLimit::disable()),
        )
}

#[derive(Deserialize, IntoParams)]
struct ShareParams {
    /// What `unlock` gave, for a link with a password.
    grant: Option<String>,
    /// A path inside the shared folder; empty for the shared item itself.
    path: Option<String>,
    /// An album inside the shared album; unset for the shared album itself.
    album: Option<Uuid>,
    /// Send as an attachment rather than inline.
    download: Option<bool>,
}

/// A file seen through a link.
#[derive(Serialize, ToSchema)]
pub struct SharedFile {
    pub name: String,
    /// Its path inside the shared folder (empty for a shared file).
    pub path: String,
    pub size: i64,
    pub mime: String,
    pub modified_at: DateTime<Utc>,
    pub has_thumb: bool,
    /// Its content: what a change to it names as its base.
    pub file_id: Uuid,
}

/// A folder seen through a link.
#[derive(Serialize, ToSchema)]
pub struct SharedFolder {
    pub name: String,
    pub path: String,
    pub files: i64,
    pub bytes: i64,
}

/// What a link shows.
#[derive(Serialize, ToSchema)]
pub struct SharedInfo {
    /// The link's name, else the item's; empty while locked.
    pub name: String,
    pub folder: bool,
    /// An album of photos: see `/s/{token}/album`.
    pub album: bool,
    /// Visitors may change the files, and in a folder add, rename and delete some.
    pub allow_edit: bool,
    /// Visitors may add photos to the album.
    pub allow_uploads: bool,
    /// A password is needed first.
    pub locked: bool,
    pub allow_download: bool,
    pub expires_at: Option<DateTime<Utc>>,
    /// The shared file (not for a folder, nor while locked).
    pub file: Option<SharedFile>,
}

/// A folder inside a link.
#[derive(Serialize, ToSchema)]
pub struct SharedTree {
    pub name: String,
    pub path: String,
    pub folders: Vec<SharedFolder>,
    pub files: Vec<SharedFile>,
}

fn shared_file(o: &Opened, e: &files_view::Entry) -> SharedFile {
    SharedFile {
        name: e.name().to_string(),
        path: o.relative(&e.path),
        size: e.size,
        mime: e.mime.clone(),
        modified_at: e.modified_at,
        has_thumb: e.has_thumb,
        file_id: e.file_id,
    }
}

/// What a link shows; counts a visit.
#[utoipa::path(get, path = "/s/{token}", tag = "share", params(ShareParams),
    responses((status = 200, body = SharedInfo), (status = 404)))]
async fn share_info(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ShareParams>,
) -> Result<Json<SharedInfo>> {
    let o = match files_share::visit(&s.db, &token, p.grant.as_deref()).await? {
        Visit::Files(o) => o,
        Visit::Album(o) => {
            if !o.locked {
                files_share::viewed(&s.db, o.album.share_id).await?;
            }
            return Ok(Json(SharedInfo {
                name: o.name,
                folder: false,
                album: true,
                allow_edit: false,
                allow_uploads: o.allow_uploads,
                locked: o.locked,
                allow_download: o.allow_download,
                expires_at: o.expires_at,
                file: None,
            }));
        }
    };
    if !o.locked {
        files_share::viewed(&s.db, o.id).await?;
    }
    let file = if o.folder || o.locked {
        None
    } else {
        Some(shared_file(&o, o.file("")?))
    };
    Ok(Json(SharedInfo {
        name: o.name.clone(),
        folder: o.folder,
        album: false,
        allow_edit: o.allow_edit,
        allow_uploads: false,
        locked: o.locked,
        allow_download: o.allow_download,
        expires_at: o.expires_at,
        file,
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct SharePassword {
    pub password: String,
}

#[derive(Serialize, ToSchema)]
pub struct ShareGrant {
    /// Send it as `grant` with every request of this link.
    pub grant: String,
}

/// Give a link's password.
#[utoipa::path(post, path = "/s/{token}/unlock", tag = "share", request_body = SharePassword,
    responses((status = 200, body = ShareGrant), (status = 401), (status = 404), (status = 429)))]
async fn share_unlock(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Json(input): Json<SharePassword>,
) -> Result<Json<ShareGrant>> {
    let grant = files_share::unlock(&s.db, &token, &input.password).await?;
    Ok(Json(ShareGrant { grant }))
}

/// A folder of a shared folder.
#[utoipa::path(get, path = "/s/{token}/tree", tag = "share", params(ShareParams),
    responses((status = 200, body = SharedTree), (status = 401), (status = 404)))]
async fn share_tree(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ShareParams>,
) -> Result<Json<SharedTree>> {
    let o = files_share::open(&s.db, &token, p.grant.as_deref()).await?;
    o.require_unlocked()?;
    if !o.folder {
        return Err(Error::not_found("folder"));
    }
    let full = o.resolve(p.path.as_deref().unwrap_or(""))?;
    let tree = o.index.tree(&full)?;
    let rel = |path: &str| {
        let parts: Vec<String> = path.split('/').map(String::from).collect();
        o.relative(&parts)
    };
    Ok(Json(SharedTree {
        name: full.last().cloned().unwrap_or_default(),
        path: o.relative(&full),
        folders: tree
            .folders
            .into_iter()
            .map(|f| SharedFolder {
                path: rel(&f.path),
                name: f.name,
                files: f.files,
                bytes: f.bytes,
            })
            .collect(),
        files: tree
            .files
            .iter()
            .filter_map(|f| {
                let parts: Vec<String> = f.path.split('/').map(String::from).collect();
                o.index.file(&parts)
            })
            .map(|e| shared_file(&o, e))
            .collect(),
    }))
}

/// A file of a link. Downloads (as attachments) only when the link allows them.
#[utoipa::path(get, path = "/s/{token}/content", tag = "share", params(ShareParams),
    responses((status = 200, description = "File bytes", content_type = "application/octet-stream"),
        (status = 401), (status = 403), (status = 404)))]
async fn share_content(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ShareParams>,
) -> Result<Response> {
    let o = files_share::open(&s.db, &token, p.grant.as_deref()).await?;
    o.require_unlocked()?;
    let download = p.download.unwrap_or(false);
    if download && !o.allow_download {
        return Err(Error::Forbidden(
            "This link doesn't allow downloads.".into(),
        ));
    }
    let e = o.file(p.path.as_deref().unwrap_or(""))?;
    let mut f = files::content(&s.db, &s.storage, o.household_id, e.file_id).await?;
    f.filename = e.name().to_string();
    Ok(file_response(f, download))
}

/// A small JPEG of a file of a link.
#[utoipa::path(get, path = "/s/{token}/thumbnail", tag = "share", params(ShareParams),
    responses((status = 200, description = "Image bytes", content_type = "image/jpeg"),
        (status = 401), (status = 404)))]
async fn share_thumbnail(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ShareParams>,
) -> Result<Response> {
    let o = files_share::open(&s.db, &token, p.grant.as_deref()).await?;
    o.require_unlocked()?;
    let e = o.file(p.path.as_deref().unwrap_or(""))?;
    thumbnail_of(&s, &o.viewer, e).await
}

/// A folder or an album of a link as a ZIP, when the link allows downloads.
#[utoipa::path(get, path = "/s/{token}/zip", tag = "share", params(ShareParams),
    responses((status = 200, description = "ZIP archive", content_type = "application/zip"),
        (status = 401), (status = 403), (status = 404)))]
async fn share_zip(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ShareParams>,
) -> Result<Response> {
    let o = match files_share::visit(&s.db, &token, p.grant.as_deref()).await? {
        Visit::Files(o) => o,
        Visit::Album(_) => {
            let o = files_share::open_album(&s.db, &token, p.grant.as_deref()).await?;
            require_download(&o)?;
            let (name, inside) = shared::zip_entries(&s.db, &o.album, p.album).await?;
            let name = format!("{name}.zip");
            let clean = o.album.strip_location;
            return Ok(zip_response(&s, o.album.household_id, inside, &name, clean));
        }
    };
    o.require_unlocked()?;
    if !o.allow_download {
        return Err(Error::Forbidden(
            "This link doesn't allow downloads.".into(),
        ));
    }
    let full = o.resolve(p.path.as_deref().unwrap_or(""))?;
    if o.index.folder(&full).is_none() {
        return Err(Error::not_found("folder"));
    }
    let from = full.len().saturating_sub(1);
    let inside: Vec<(Uuid, String)> = files_view::under(&o.index.entries, &full)
        .into_iter()
        .map(|e| (e.file_id, e.path[from..].join("/")))
        .collect();
    let name = format!("{}.zip", full.last().map(String::as_str).unwrap_or("Homy"));
    Ok(zip_response(&s, o.household_id, inside, &name, false))
}

fn require_download(o: &OpenedAlbum) -> Result<()> {
    if o.allow_download {
        Ok(())
    } else {
        Err(Error::Forbidden(
            "This link doesn't allow downloads.".into(),
        ))
    }
}

/// The album of a link, or one below it: its sub-albums and all its photos.
#[utoipa::path(get, path = "/s/{token}/album", tag = "share", params(ShareParams),
    responses((status = 200, body = SharedAlbum), (status = 401), (status = 404)))]
async fn share_album(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ShareParams>,
) -> Result<Json<SharedAlbum>> {
    let o = files_share::open_album(&s.db, &token, p.grant.as_deref()).await?;
    Ok(Json(shared::album(&s.db, &o.album, p.album).await?))
}

/// A small JPEG of a photo of a shared album.
#[utoipa::path(get, path = "/s/{token}/photos/{id}/thumbnail", tag = "share", params(ShareParams),
    responses((status = 200, description = "Image bytes", content_type = "image/jpeg"),
        (status = 401), (status = 404)))]
async fn share_photo_thumbnail(
    State(s): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Query(p): Query<ShareParams>,
) -> Result<Response> {
    let o = files_share::open_album(&s.db, &token, p.grant.as_deref()).await?;
    let (f, fixed) = shared::picture(&s.db, &s.storage, &o.album, id, Rendition::Thumbnail).await?;
    Ok(photo_response(f, false, fixed))
}

/// A photo of a shared album as browsers show it, or with `download` its file when the link
/// allows it.
#[utoipa::path(get, path = "/s/{token}/photos/{id}/file", tag = "share", params(ShareParams),
    responses((status = 200, description = "Image bytes", content_type = "application/octet-stream"),
        (status = 401), (status = 403), (status = 404)))]
async fn share_photo_file(
    State(s): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Query(p): Query<ShareParams>,
) -> Result<Response> {
    let o = files_share::open_album(&s.db, &token, p.grant.as_deref()).await?;
    let download = p.download.unwrap_or(false);
    let rendition = if download {
        require_download(&o)?;
        Rendition::Original
    } else {
        Rendition::View
    };
    let (f, fixed) = shared::picture(&s.db, &s.storage, &o.album, id, rendition).await?;
    Ok(photo_response(f, download, fixed))
}

/// Play a video of a shared album, or a Live Photo's motion; answers byte ranges.
#[utoipa::path(get, path = "/s/{token}/photos/{id}/video", tag = "share", params(ShareParams),
    responses((status = 206, description = "Part of the video", content_type = "video/mp4"),
        (status = 200, description = "The video", content_type = "video/mp4"),
        (status = 401), (status = 404), (status = 416)))]
async fn share_photo_video(
    State(s): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Query(p): Query<ShareParams>,
    headers: HeaderMap,
) -> Result<Response> {
    let o = files_share::open_album(&s.db, &token, p.grant.as_deref()).await?;
    let range = parse_range(&headers);
    let (start, end, max) = match range {
        Some((start, end)) => (start, end, STREAM_CHUNK),
        None => (0, None, u64::MAX),
    };
    let part = shared::video(&s.db, &s.storage, &o.album, id, start, end, max).await?;
    Ok(range_response(part, range.is_some()))
}

/// Multipart form of a visitor's photo.
#[derive(ToSchema)]
#[allow(dead_code)]
struct VisitorPhotoForm {
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
    /// What the visitor calls themselves.
    name: Option<String>,
}

/// Send a photo or a video to a shared album that takes them. It waits there until a member
/// accepts it.
#[utoipa::path(post, path = "/s/{token}/photos", tag = "share", params(ShareParams),
    request_body(content = VisitorPhotoForm, content_type = "multipart/form-data"),
    responses((status = 202), (status = 400), (status = 401), (status = 403), (status = 404),
        (status = 409), (status = 429)))]
async fn share_add_photo(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ShareParams>,
    form: Multipart,
) -> Result<StatusCode> {
    let o = files_share::open_album(&s.db, &token, p.grant.as_deref()).await?;
    if !o.allow_uploads {
        return Err(Error::Forbidden("This link doesn't take photos.".into()));
    }
    // Before a byte of it is read.
    let place = shared::sending(o.album.share_id)?;
    shared::room(&s.db, o.album.share_id, 0).await?;
    let up = read_media(&s, form).await?;
    let input = VisitorFile {
        visitor_name: up.field("name"),
        filename: up.filename,
        mime: up.mime,
        bytes: up.bytes,
    };
    let size = input.bytes.len();
    shared::receive(&s.db, &s.storage, &o.album, &place, input).await?;
    homy_logs::Entry::new(
        homy_logs::Level::Info,
        "album.visitor_photo",
        "a visitor sent a photo to a shared album",
    )
    .with("share_id", o.album.share_id.to_string())
    .with("bytes", size)
    .record();
    Ok(StatusCode::ACCEPTED)
}

/// Save a file of a link that lets visitors change it; what it was becomes an earlier version. 409
/// (`changed`) when it has another content than the one the change started from.
#[utoipa::path(put, path = "/s/{token}/content", tag = "share", params(ShareParams),
    request_body(content = ContentForm, content_type = "multipart/form-data"),
    responses((status = 200, body = Saved), (status = 401), (status = 403), (status = 404),
        (status = 409), (status = 429)))]
async fn share_save(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ShareParams>,
    form: Multipart,
) -> Result<Json<Saved>> {
    let o = files_share::open(&s.db, &token, p.grant.as_deref()).await?;
    // Before a byte of it is read.
    let target = o.editable(p.path.as_deref().unwrap_or(""))?;
    let _place = shared::sending(o.id)?;
    Ok(Json(
        o.saved(save_content(&s, &o.viewer, target, form).await?),
    ))
}

/// Edit a picture of a link that lets visitors change it, in place.
#[utoipa::path(post, path = "/s/{token}/picture", tag = "share", params(ShareParams),
    request_body = PictureEdit,
    responses((status = 200, body = Option<Saved>), (status = 400), (status = 401), (status = 403),
        (status = 404), (status = 409), (status = 429)))]
async fn share_picture(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ShareParams>,
    Json(input): Json<PictureEdit>,
) -> Result<Json<Option<Saved>>> {
    let o = files_share::open(&s.db, &token, p.grant.as_deref()).await?;
    let target = o.editable(p.path.as_deref().unwrap_or(""))?;
    if input.copy_as.is_some() {
        return Err(Error::validation("A link changes the picture in place."));
    }
    let _place = shared::sending(o.id)?;
    let saved = edit_picture(&s, &o.viewer, target, input).await?;
    Ok(Json(saved.map(|saved| o.saved(saved))))
}

/// Multipart form of a visitor's file.
#[derive(ToSchema)]
#[allow(dead_code)]
struct VisitorFileForm {
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
}

/// Where a visitor's file went.
#[derive(Serialize, ToSchema)]
pub struct AddedFile {
    /// Its path inside the shared folder: a name already there got a number.
    pub path: String,
}

/// Add a file to a shared folder (`path`: one inside it) that lets visitors change it.
#[utoipa::path(post, path = "/s/{token}/files", tag = "share", params(ShareParams),
    request_body(content = VisitorFileForm, content_type = "multipart/form-data"),
    responses((status = 201, body = AddedFile), (status = 400), (status = 401), (status = 403),
        (status = 404), (status = 429)))]
async fn share_add_file(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ShareParams>,
    form: Multipart,
) -> Result<(StatusCode, Json<AddedFile>)> {
    let o = files_share::open(&s.db, &token, p.grant.as_deref()).await?;
    let folder = p.path.as_deref().unwrap_or("");
    // Before a byte of it is read.
    o.takes_files(folder)?;
    let _place = shared::sending(o.id)?;
    let up = upload::read(form, s.config.max_upload_bytes).await?;
    let mime = up.mime.as_deref();
    let path = (o.add(&s.db, &s.storage, folder, &up.filename, mime, up.bytes)).await?;
    Ok((StatusCode::CREATED, Json(AddedFile { path })))
}

#[derive(Deserialize, ToSchema)]
pub struct ShareRename {
    pub name: String,
}

/// Rename a file of a shared folder that lets visitors change it.
#[utoipa::path(post, path = "/s/{token}/rename", tag = "share", params(ShareParams),
    request_body = ShareRename,
    responses((status = 204), (status = 400), (status = 401), (status = 403), (status = 404),
        (status = 409)))]
async fn share_rename(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ShareParams>,
    Json(input): Json<ShareRename>,
) -> Result<StatusCode> {
    let o = files_share::open(&s.db, &token, p.grant.as_deref()).await?;
    let path = p.path.as_deref().unwrap_or("");
    o.rename(&s.db, &s.storage, path, &input.name).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Put a file of a shared folder that lets visitors change it in the Trash.
#[utoipa::path(delete, path = "/s/{token}/content", tag = "share", params(ShareParams),
    responses((status = 204), (status = 401), (status = 403), (status = 404)))]
async fn share_delete(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ShareParams>,
) -> Result<StatusCode> {
    let o = files_share::open(&s.db, &token, p.grant.as_deref()).await?;
    let path = p.path.as_deref().unwrap_or("");
    o.remove(&s.db, &s.storage, path).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// How the member can share, besides what an item itself allows.
#[utoipa::path(get, path = "/shares/ways", tag = "share",
    responses((status = 200, body = ShareWays)))]
async fn share_ways(State(s): State<AppState>, _a: Auth) -> Json<ShareWays> {
    let url = s.public_url();
    Json(share_mail::ways(s.config.mail.as_ref(), url.as_deref()))
}

#[derive(Serialize, ToSchema)]
pub struct ShareEmailed {
    /// How many people it was sent to.
    pub sent: usize,
}

/// Send one of the member's links by email.
#[utoipa::path(post, path = "/shares/email", tag = "share", request_body = ShareEmail,
    responses((status = 200, body = ShareEmailed), (status = 400), (status = 404), (status = 429)))]
async fn share_email(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<ShareEmail>,
) -> Result<Json<ShareEmailed>> {
    let url = s.public_url();
    let mailer = s.config.mail.as_ref();
    let sent = share_mail::send(&s.db, s.storage.key(), &a, mailer, url.as_deref(), input).await?;
    Ok(Json(ShareEmailed { sent }))
}
