use super::documents::file_response;
use crate::routes::upload::{PictureEdit, edit_picture};
use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::Response,
};
use chrono::NaiveDate;
use homy_core::{
    Error, Result,
    files::FileContent,
    files_edit::{self, FileVersions, Saved, Target},
    photos::{
        self, Album, AlbumPhotos, FilePhotos, Filed, MonthCount, NewAlbum, NewPhoto, Photo,
        PhotoPage, PhotoQuery, PhotoSection, SectionGroup, UpdateAlbum, UpdatePhoto,
        shared::{self, AlbumReach, VisitorDecided, VisitorDecision, VisitorPhoto},
    },
    spaces::SpaceFilter,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    let upload = OpenApiRouter::new()
        .routes(routes!(upload_photo))
        .routes(routes!(photo_motion))
        // The handler enforces `HOMY_MAX_UPLOAD_MB` itself.
        .layer(DefaultBodyLimit::disable());
    OpenApiRouter::new()
        .merge(upload)
        .merge(super::photo_insights::router())
        .routes(routes!(list_photos))
        .routes(routes!(photo_months))
        .routes(routes!(photo_sections))
        .routes(routes!(get_photo, update_photo, delete_photo))
        .routes(routes!(photo_file))
        .routes(routes!(photo_picture))
        .routes(routes!(photo_versions))
        .routes(routes!(photo_version_content))
        .routes(routes!(photo_version_restore))
        .routes(routes!(photo_thumbnail))
        .routes(routes!(photo_stream))
        .routes(routes!(photo_video))
        .routes(routes!(photo_support))
        .routes(routes!(photos_on_this_day))
        .routes(routes!(file_photos))
        .routes(routes!(list_albums, create_album))
        .routes(routes!(update_album, delete_album))
        .routes(routes!(add_album_photos))
        .routes(routes!(remove_album_photo))
        .routes(routes!(album_reach))
        .routes(routes!(visitor_photos))
        .routes(routes!(visitor_photo_thumbnail))
        .routes(routes!(decide_visitor_photos))
}

/// Multipart upload form.
#[derive(ToSchema)]
#[allow(dead_code)]
struct PhotoForm {
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
    /// `mine` or `family` (default: the member's preference).
    space: Option<String>,
}

/// Read an upload of Photos: videos up to `HOMY_MAX_VIDEO_MB`, images up to `HOMY_MAX_UPLOAD_MB`.
pub(crate) async fn read_media(
    s: &AppState,
    form: Multipart,
) -> Result<crate::routes::upload::Upload> {
    let up = crate::routes::upload::read(form, s.config.max_video_bytes).await?;
    let mime = homy_core::files::guess_mime(&up.filename, up.mime.as_deref());
    if !homy_core::video::is_video(&mime) && up.bytes.len() > s.config.max_upload_bytes {
        return Err(Error::validation(format!(
            "file is larger than {} MB",
            s.config.max_upload_bytes / 1024 / 1024
        )));
    }
    Ok(up)
}

/// Upload an image or a video to the timeline. The thumbnail (a video's poster) is made in the
/// background.
#[utoipa::path(post, path = "/photos", tag = "photos",
    request_body(content = PhotoForm, content_type = "multipart/form-data"),
    responses((status = 201, body = Photo)))]
async fn upload_photo(
    State(s): State<AppState>,
    a: Auth,
    form: Multipart,
) -> Result<(StatusCode, Json<Photo>)> {
    let up = read_media(&s, form).await?;
    let input = NewPhoto {
        space: up
            .field("space")
            .map(|v| {
                serde_json::from_value(serde_json::Value::String(v))
                    .map_err(|_| Error::validation("space must be mine or family"))
            })
            .transpose()?,
        filename: up.filename,
        mime: up.mime,
        bytes: up.bytes,
    };
    let photo = photos::upload(&s.db, &s.storage, &a.viewer(), input).await?;
    Ok((StatusCode::CREATED, Json(photo)))
}

/// Add the motion video of a Live Photo (the `.MOV` an iPhone pairs with a `.HEIC`).
#[utoipa::path(post, path = "/photos/{id}/motion", tag = "photos",
    request_body(content = PhotoForm, content_type = "multipart/form-data"),
    responses((status = 200, body = Photo)))]
async fn photo_motion(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    form: Multipart,
) -> Result<Json<Photo>> {
    let up = read_media(&s, form).await?;
    let input = NewPhoto {
        space: None,
        filename: up.filename,
        mime: up.mime,
        bytes: up.bytes,
    };
    Ok(Json(
        photos::attach_motion(&s.db, &s.storage, &a.viewer(), id, input).await?,
    ))
}

#[derive(Serialize, ToSchema)]
struct StreamLink {
    /// Plays the video for a few hours without a session (for `<video src>`).
    url: String,
}

/// A link that plays a video, or a Live Photo's motion.
#[utoipa::path(post, path = "/photos/{id}/stream", tag = "photos",
    responses((status = 200, body = StreamLink), (status = 404)))]
async fn photo_stream(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<StreamLink>> {
    let url = photos::stream_link(&s.db, &s.storage, &a.viewer(), id, chrono::Utc::now()).await?;
    Ok(Json(StreamLink { url }))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct StreamQuery {
    /// Household.
    h: Uuid,
    /// Expiry, in Unix seconds.
    e: i64,
    /// Signature.
    s: String,
}

/// `bytes=a-b`, `bytes=a-`; anything else (suffixes, several ranges) is ignored.
pub(crate) fn parse_range(headers: &HeaderMap) -> Option<(u64, Option<u64>)> {
    let v = headers.get(header::RANGE)?.to_str().ok()?;
    let (start, end) = v.strip_prefix("bytes=")?.split_once('-')?;
    if end.contains(',') {
        return None;
    }
    let start: u64 = start.trim().parse().ok()?;
    let end = match end.trim() {
        "" => None,
        e => Some(e.parse::<u64>().ok()?),
    };
    Some((start, end))
}

/// Play a video from a link made by `POST /photos/{id}/stream`; answers byte ranges.
#[utoipa::path(get, path = "/photos/{id}/video", tag = "photos", params(StreamQuery),
    responses((status = 206, description = "Part of the video", content_type = "video/mp4"),
              (status = 200, description = "The video", content_type = "video/mp4"),
              (status = 403), (status = 416)))]
async fn photo_video(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Query(q): Query<StreamQuery>,
    headers: HeaderMap,
) -> Result<Response> {
    let range = parse_range(&headers);
    let part = photos::stream(
        &s.db,
        &s.storage,
        q.h,
        id,
        q.e,
        &q.s,
        chrono::Utc::now(),
        range,
    )
    .await?;
    Ok(range_response(part, range.is_some()))
}

/// Part of a video, as a player asked for it.
pub(crate) fn range_response(part: homy_core::files::FileRange, partial: bool) -> Response {
    let end = part.start + part.bytes.len() as u64;
    let mut r = Response::new(Body::from(part.bytes));
    let h = r.headers_mut();
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    if let Ok(v) = HeaderValue::from_str(&part.mime) {
        h.insert(header::CONTENT_TYPE, v);
    }
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=3600"),
    );
    if partial {
        *r.status_mut() = StatusCode::PARTIAL_CONTENT;
        if let Ok(v) = format!("bytes {}-{}/{}", part.start, end - 1, part.total).parse() {
            r.headers_mut().insert(header::CONTENT_RANGE, v);
        }
    }
    r
}

#[derive(Serialize, ToSchema)]
struct PhotoSupport {
    /// ffmpeg is installed: videos get a poster and play in every browser.
    video: bool,
}

/// What this server can do with videos.
#[utoipa::path(get, path = "/photos/support", tag = "photos",
    responses((status = 200, body = PhotoSupport)))]
async fn photo_support(_a: Auth) -> Json<PhotoSupport> {
    Json(PhotoSupport {
        video: tokio::task::spawn_blocking(homy_core::video::available)
            .await
            .unwrap_or(false),
    })
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct OnThisDayQuery {
    /// The member's local date (defaults to the server's).
    today: Option<NaiveDate>,
}

/// Photos taken on this day in earlier years, newest first.
#[utoipa::path(get, path = "/photos/on-this-day", tag = "photos", params(OnThisDayQuery),
    responses((status = 200, body = Vec<Photo>)))]
async fn photos_on_this_day(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<OnThisDayQuery>,
) -> Result<Json<Vec<Photo>>> {
    let today = q.today.unwrap_or_else(|| chrono::Local::now().date_naive());
    Ok(Json(photos::on_this_day(&s.db, &a.viewer(), today).await?))
}

/// The timeline, newest first; by space, album or month.
#[utoipa::path(get, path = "/photos", tag = "photos", params(PhotoQuery),
    responses((status = 200, body = PhotoPage)))]
async fn list_photos(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<PhotoQuery>,
) -> Result<Json<PhotoPage>> {
    Ok(Json(photos::list(&s.db, &a.viewer(), q).await?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct MonthsQuery {
    #[param(inline)]
    space: Option<SpaceFilter>,
}

/// How many photos each month has, newest first.
#[utoipa::path(get, path = "/photos/months", tag = "photos", params(MonthsQuery),
    responses((status = 200, body = Vec<MonthCount>)))]
async fn photo_months(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<MonthsQuery>,
) -> Result<Json<Vec<MonthCount>>> {
    Ok(Json(photos::months(&s.db, &a.viewer(), q.space).await?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct SectionsQuery {
    #[param(inline)]
    group: Option<SectionGroup>,
    /// The time zone of the days, such as `Europe/Zurich` (default: UTC).
    tz: Option<String>,
}

/// The sections of the timeline (days, months or years) with their sizes, in the same order and
/// with the same filters as the photos.
#[utoipa::path(get, path = "/photos/sections", tag = "photos", params(PhotoQuery, SectionsQuery),
    responses((status = 200, body = Vec<PhotoSection>)))]
async fn photo_sections(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<PhotoQuery>,
    Query(by): Query<SectionsQuery>,
) -> Result<Json<Vec<PhotoSection>>> {
    let group = by.group.unwrap_or_default();
    Ok(Json(
        photos::sections(&s.db, &a.viewer(), &q, group, by.tz.as_deref()).await?,
    ))
}

#[utoipa::path(get, path = "/photos/{id}", tag = "photos",
    responses((status = 200, body = Photo), (status = 404)))]
async fn get_photo(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Photo>> {
    Ok(Json(photos::get(&s.db, &a.viewer(), id).await?))
}

/// Move a photo between the member's own space and the Family space.
#[utoipa::path(patch, path = "/photos/{id}", tag = "photos", request_body = UpdatePhoto,
    responses((status = 200, body = Photo)))]
async fn update_photo(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdatePhoto>,
) -> Result<Json<Photo>> {
    Ok(Json(photos::update(&s.db, &a.viewer(), id, input).await?))
}

#[utoipa::path(delete, path = "/photos/{id}", tag = "photos", responses((status = 204)))]
async fn delete_photo(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    photos::delete(&s.db, &s.storage, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct DownloadParams {
    /// Send as an attachment instead of inline.
    download: Option<bool>,
    /// With `download`, a file any device opens (a JPEG for HEIC, an MP4 for converted videos).
    compatible: Option<bool>,
    /// Anything that changes with the picture (see `Look`).
    #[serde(rename = "v")]
    _v: Option<String>,
}

/// An edit changes the picture of a photo: its address changes with it, for who keeps pictures.
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct Look {
    /// Anything that changes with the picture.
    #[serde(rename = "v")]
    _v: Option<String>,
}

/// The image to show (a JPEG for HEIC photos), or with `download` the original file.
#[utoipa::path(get, path = "/photos/{id}/file", tag = "photos", params(DownloadParams),
    responses((status = 200, description = "Image bytes", content_type = "application/octet-stream")))]
async fn photo_file(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(p): Query<DownloadParams>,
) -> Result<Response> {
    let download = p.download.unwrap_or(false);
    let rendition = if download && p.compatible.unwrap_or(false) {
        photos::Rendition::Compatible
    } else if download {
        photos::Rendition::Original
    } else {
        photos::Rendition::View
    };
    let (f, fixed) = photos::content(&s.db, &s.storage, &a.viewer(), id, rendition).await?;
    Ok(photo_response(f, download, fixed))
}

/// A JPEG thumbnail (the image to show until it is ready).
#[utoipa::path(get, path = "/photos/{id}/thumbnail", tag = "photos", params(Look),
    responses((status = 200, description = "Image bytes", content_type = "image/jpeg")))]
async fn photo_thumbnail(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    _look: Query<Look>,
) -> Result<Response> {
    let (f, fixed) = photos::content(
        &s.db,
        &s.storage,
        &a.viewer(),
        id,
        photos::Rendition::Thumbnail,
    )
    .await?;
    Ok(photo_response(f, false, fixed))
}

/// Edit a photo, in place or as another one. Only for the member who added it; a Live Photo is only
/// edited as another one.
#[utoipa::path(post, path = "/photos/{id}/picture", tag = "photos", request_body = PictureEdit,
    responses((status = 200, body = Option<Saved>), (status = 400), (status = 403),
        (status = 404), (status = 409)))]
async fn photo_picture(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(p): Json<PictureEdit>,
) -> Result<Json<Option<Saved>>> {
    let done = edit_picture(&s, &a.viewer(), Target::Photo(id), p).await?;
    Ok(Json(done))
}

/// The versions of a photo, for the member who added it: a crop may have left something out.
#[utoipa::path(get, path = "/photos/{id}/versions", tag = "photos",
    responses((status = 200, body = FileVersions), (status = 403), (status = 404)))]
async fn photo_versions(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<FileVersions>> {
    let v = a.viewer();
    Ok(Json(
        files_edit::versions(&s.db, &v, Target::Photo(id)).await?,
    ))
}

/// The content of an earlier version.
#[utoipa::path(get, path = "/photos/{id}/versions/{version}/content", tag = "photos",
    responses((status = 200, description = "File bytes", content_type = "application/octet-stream"),
        (status = 403), (status = 404)))]
async fn photo_version_content(
    State(s): State<AppState>,
    a: Auth,
    Path((id, version)): Path<(Uuid, Uuid)>,
) -> Result<Response> {
    let v = a.viewer();
    let f = files_edit::version_content(&s.db, &s.storage, &v, Target::Photo(id), version).await?;
    Ok(file_response(f, false))
}

/// Put an earlier version back; the current picture becomes a version.
#[utoipa::path(post, path = "/photos/{id}/versions/{version}/restore", tag = "photos",
    responses((status = 200, body = Saved), (status = 403), (status = 404)))]
async fn photo_version_restore(
    State(s): State<AppState>,
    a: Auth,
    Path((id, version)): Path<(Uuid, Uuid)>,
) -> Result<Json<Saved>> {
    let v = a.viewer();
    let saved = files_edit::restore(&s.db, &s.storage, &v, Target::Photo(id), version).await?;
    Ok(Json(saved))
}

/// A file response, kept by the browser for an hour: the grid shows the same photos again and again.
/// A stand-in for an image still being made is not cached.
pub(crate) fn photo_response(f: FileContent, download: bool, fixed: bool) -> Response {
    let mut r = file_response(f, download);
    let cache = if fixed {
        "private, max-age=3600"
    } else {
        "no-store"
    };
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    r
}

/// File photos in an album, the folder they get on connected storages; a pattern such as
/// `%year/%month` sorts them into sub-albums by date. Without an album they leave theirs.
#[utoipa::path(post, path = "/photos/file", tag = "photos", request_body = FilePhotos,
    responses((status = 200, body = Filed)))]
async fn file_photos(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<FilePhotos>,
) -> Result<Json<Filed>> {
    Ok(Json(photos::file_photos(&s.db, &a.viewer(), input).await?))
}

#[utoipa::path(get, path = "/albums", tag = "photos", responses((status = 200, body = Vec<Album>)))]
async fn list_albums(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Album>>> {
    Ok(Json(photos::albums(&s.db, &a.viewer()).await?))
}

#[utoipa::path(post, path = "/albums", tag = "photos", request_body = NewAlbum,
    responses((status = 201, body = Album)))]
async fn create_album(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewAlbum>,
) -> Result<(StatusCode, Json<Album>)> {
    let album = photos::create_album(&s.db, &a.viewer(), input).await?;
    Ok((StatusCode::CREATED, Json(album)))
}

#[utoipa::path(patch, path = "/albums/{id}", tag = "photos", request_body = UpdateAlbum,
    responses((status = 200, body = Album)))]
async fn update_album(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateAlbum>,
) -> Result<Json<Album>> {
    Ok(Json(
        photos::update_album(&s.db, &a.viewer(), id, input).await?,
    ))
}

/// Delete an album; its photos stay in the timeline.
#[utoipa::path(delete, path = "/albums/{id}", tag = "photos", responses((status = 204)))]
async fn delete_album(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    photos::delete_album(&s.db, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/albums/{id}/photos", tag = "photos", request_body = AlbumPhotos,
    responses((status = 200, body = Album)))]
async fn add_album_photos(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<AlbumPhotos>,
) -> Result<Json<Album>> {
    Ok(Json(
        photos::add_to_album(&s.db, &a.viewer(), id, input).await?,
    ))
}

#[utoipa::path(delete, path = "/albums/{id}/photos/{photo_id}", tag = "photos",
    responses((status = 200, body = Album)))]
async fn remove_album_photo(
    State(s): State<AppState>,
    a: Auth,
    Path((id, photo_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Album>> {
    Ok(Json(
        photos::remove_from_album(&s.db, &a.viewer(), id, photo_id).await?,
    ))
}

/// How much a link to the album would show: with its sub-albums, and what only I see.
#[utoipa::path(get, path = "/albums/{id}/reach", tag = "photos",
    responses((status = 200, body = AlbumReach), (status = 404)))]
async fn album_reach(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<AlbumReach>> {
    Ok(Json(shared::reach(&s.db, &a.viewer(), id).await?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct VisitorPhotosQuery {
    album_id: Option<Uuid>,
}

/// Photos visitors sent through links to albums I can edit, waiting to be accepted.
#[utoipa::path(get, path = "/visitor-photos", tag = "photos", params(VisitorPhotosQuery),
    responses((status = 200, body = Vec<VisitorPhoto>)))]
async fn visitor_photos(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<VisitorPhotosQuery>,
) -> Result<Json<Vec<VisitorPhoto>>> {
    Ok(Json(shared::waiting(&s.db, &a, q.album_id).await?))
}

#[utoipa::path(get, path = "/visitor-photos/{id}/thumbnail", tag = "photos",
    responses((status = 200, description = "Image bytes", content_type = "image/jpeg"),
        (status = 404)))]
async fn visitor_photo_thumbnail(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Response> {
    let f = shared::waiting_thumbnail(&s.db, &s.storage, &a, id).await?;
    Ok(photo_response(f, false, true))
}

/// Add visitors' photos to their album, or delete them.
#[utoipa::path(post, path = "/visitor-photos/decision", tag = "photos",
    request_body = VisitorDecision, responses((status = 200, body = VisitorDecided)))]
async fn decide_visitor_photos(
    State(s): State<AppState>,
    a: Auth,
    Json(d): Json<VisitorDecision>,
) -> Result<Json<VisitorDecided>> {
    Ok(Json(shared::decide(&s.db, &s.storage, &a, d).await?))
}
