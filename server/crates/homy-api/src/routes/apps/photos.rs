use super::documents::file_response;
use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
};
use chrono::NaiveDate;
use homy_core::{
    Error, Result,
    files::FileContent,
    photos::{
        self, Album, AlbumPhotos, FilePhotos, Filed, MonthCount, NewAlbum, NewPhoto, Photo,
        PhotoPage, PhotoQuery, UpdateAlbum, UpdatePhoto,
    },
    spaces::SpaceFilter,
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    let upload = OpenApiRouter::new()
        .routes(routes!(upload_photo))
        // The handler enforces `HOMY_MAX_UPLOAD_MB` itself.
        .layer(DefaultBodyLimit::disable());
    OpenApiRouter::new()
        .merge(upload)
        .routes(routes!(list_photos))
        .routes(routes!(photo_months))
        .routes(routes!(get_photo, update_photo, delete_photo))
        .routes(routes!(photo_file))
        .routes(routes!(photo_thumbnail))
        .routes(routes!(photos_on_this_day))
        .routes(routes!(file_photos))
        .routes(routes!(list_albums, create_album))
        .routes(routes!(update_album, delete_album))
        .routes(routes!(add_album_photos))
        .routes(routes!(remove_album_photo))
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

/// Upload an image to the timeline. The thumbnail is made in the background.
#[utoipa::path(post, path = "/photos", tag = "photos",
    request_body(content = PhotoForm, content_type = "multipart/form-data"),
    responses((status = 201, body = Photo)))]
async fn upload_photo(
    State(s): State<AppState>,
    a: Auth,
    form: Multipart,
) -> Result<(StatusCode, Json<Photo>)> {
    let up = crate::routes::upload::read(form, s.config.max_upload_bytes).await?;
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
    let rendition = if download {
        photos::Rendition::Original
    } else {
        photos::Rendition::View
    };
    let (f, fixed) = photos::content(&s.db, &s.storage, &a.viewer(), id, rendition).await?;
    Ok(photo_response(f, download, fixed))
}

/// A JPEG thumbnail (the image to show until it is ready).
#[utoipa::path(get, path = "/photos/{id}/thumbnail", tag = "photos",
    responses((status = 200, description = "Image bytes", content_type = "image/jpeg")))]
async fn photo_thumbnail(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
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

/// A file response; a stand-in for an image still being made is not cached.
fn photo_response(f: FileContent, download: bool, fixed: bool) -> Response {
    let mut r = file_response(f, download);
    if !fixed {
        r.headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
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
