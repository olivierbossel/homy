//! Photos: a timeline of the household's photos (Family and each member's own), thumbnails made in
//! the background with the date read from EXIF, and albums (see [`albums`]).

mod albums;
pub mod analysis;
pub mod blur;
pub mod compression;
pub mod devices;
pub mod documents;
pub mod explore;
pub mod people;
pub mod preferences;
pub mod settings;
pub mod shared;
mod signatures;
mod smart_sort;
pub mod tools;
pub mod vocabulary;

pub use albums::*;

use crate::error::{Error, Result};
use crate::files::{self, FileContent};
use crate::new_id;
use crate::spaces::{self, Scope, Space, SpaceFilter, Viewer};
use crate::storage::Stores;
use bytes::Bytes;
use chrono::{DateTime, Datelike, NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgConnection, PgPool};
use std::io::Cursor;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Job kind that makes a photo's thumbnail and reads its EXIF date; for a video, its poster and a
/// copy browsers play; for a Live Photo, the playable copy of its motion.
pub const THUMB_JOB: &str = "photo.thumbnail";
/// Longest side of a thumbnail, in pixels.
const THUMB_SIZE: u32 = 512;
/// Longest side of the JPEG shown for a HEIC photo.
const PREVIEW_SIZE: u32 = 2560;
/// Image types Photos can read (HEIC/HEIF through [`crate::heif`]).
pub const IMAGE_TYPES: &[&str] = &[
    "image/jpeg",
    "image/png",
    "image/webp",
    "image/heic",
    "image/heif",
];

/// Whether Photos takes a file of this type: an image or a video.
pub fn accepts(mime: &str) -> bool {
    IMAGE_TYPES.contains(&mime) || crate::video::is_video(mime)
}

/// How long a link to play a video works.
const STREAM_LINK_HOURS: i64 = 6;
/// The most bytes one video range response sends.
pub const STREAM_CHUNK: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Photo {
    pub id: Uuid,
    /// `photo`, `video`, or `live` (a still with a short motion video).
    pub kind: String,
    /// How long a video, or a Live Photo's motion, lasts.
    pub duration_ms: Option<i32>,
    /// The member whose own space holds it; `None` for the Family space.
    pub space_id: Uuid,
    /// Waiting for a guardian to share it with the Family.
    pub awaiting_approval: bool,
    /// `pending` until the thumbnail is made, then `ready` (or `failed`).
    pub status: String,
    /// When it was taken (from EXIF), if known.
    pub taken_at: Option<DateTime<Utc>>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub filename: String,
    pub mime: String,
    pub size_bytes: i64,
    pub created_at: DateTime<Utc>,
    /// The album it is filed in: its folder on connected storages.
    pub home_album_id: Option<Uuid>,
    /// Where it was taken: the nearest city and its country (from GPS).
    pub place_city: Option<String>,
    pub place_country: Option<String>,
    /// A sentence describing it (when a provider describes photos).
    pub caption: Option<String>,
    /// `document`, `receipt` or `screenshot` when analysis found it is one.
    pub document_kind: Option<String>,
    /// Compressed already, or tried and kept as it was: compressing it again does nothing.
    pub compressed: bool,
    /// Its blur, to show until the photo is loaded: a ThumbHash, as base64. Made with the thumbnail.
    pub thumbhash: Option<String>,
    /// The member who added it: the only one who may edit its picture.
    pub created_by: Option<Uuid>,
    /// Its file, which is another one after each edit.
    pub file_id: Uuid,
}

impl Photo {
    /// The date the timeline sorts by.
    pub fn when(&self) -> DateTime<Utc> {
        self.taken_at.unwrap_or(self.created_at)
    }
}

macro_rules! columns {
    () => {
        "p.id, p.kind, p.duration_ms, p.space_id, (p.family_requested_at IS NOT NULL) AS awaiting_approval, \
         p.status, p.taken_at, p.width, p.height, f.filename, f.mime, f.size_bytes, p.created_at, \
         p.home_album_id, p.place_city, p.place_country, p.caption, p.document_kind, \
         (p.compression IS NOT NULL) AS compressed, p.thumbhash, p.created_by, p.file_id"
    };
}
/// The columns of a [`Photo`], from `photos p` joined to `files f`.
const COLUMNS: &str = columns!();
const SELECT: &str = concat!(
    "SELECT ",
    columns!(),
    " FROM photos p JOIN files f ON f.id = p.file_id"
);

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PhotoQuery {
    #[param(inline)]
    pub space: Option<SpaceFilter>,
    pub album_id: Option<Uuid>,
    /// With `album_id`, the photos of its sub-albums too.
    pub nested: Option<bool>,
    /// `YYYY-MM`: only photos of that month.
    pub month: Option<String>,
    /// Oldest first (else newest first).
    pub oldest_first: Option<bool>,
    /// Leave out screenshots and photos of documents.
    pub hide_documents: Option<bool>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PhotoPage {
    pub items: Vec<Photo>,
    pub total: i64,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct MonthCount {
    /// `YYYY-MM`.
    pub month: String,
    pub count: i64,
}

/// How the timeline is cut into sections.
#[derive(Debug, Clone, Copy, Default, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum SectionGroup {
    Day,
    #[default]
    Month,
    Year,
}

/// A section of the timeline: a day, a month or a year.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct PhotoSection {
    /// `YYYY-MM-DD`, `YYYY-MM` or `YYYY`.
    pub key: String,
    pub count: i64,
    /// How many of them are videos.
    pub videos: i64,
}

pub struct NewPhoto {
    pub filename: String,
    pub mime: Option<String>,
    pub bytes: Bytes,
    pub space: Option<Space>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdatePhoto {
    pub space: Option<Space>,
}

fn check_month(m: &str) -> Result<()> {
    NaiveDate::parse_from_str(&format!("{m}-01"), "%Y-%m-%d")
        .map(|_| ())
        .map_err(|_| Error::validation("month must be YYYY-MM"))
}

// ---------------------------------------------------------------- photos

/// Store an uploaded image as a photo in the member's chosen space (their default when unset).
pub async fn upload(db: &PgPool, storage: &Stores, v: &Viewer, input: NewPhoto) -> Result<Photo> {
    let filename = files::clean_filename(&input.filename);
    let mime = files::guess_mime(&filename, input.mime.as_deref());
    if !accepts(&mime) {
        return Err(Error::validation(
            "Photos takes JPEG, PNG, WebP or HEIC images and MP4, MOV or WebM videos. Other files \
             belong in Documents.",
        ));
    }
    let space = match input.space {
        Some(s) => s,
        None => default_space(db, v).await?,
    };
    let (owner, awaiting) = spaces::place(db, v, space).await?;
    let file_id = files::store(
        db,
        storage,
        v.household_id,
        v.user_id,
        owner,
        &filename,
        Some(&mime),
        input.bytes,
    )
    .await?;
    let mut tx = db.begin().await?;
    let id = insert(&mut tx, v.household_id, file_id, owner, v.user_id).await?;
    tx.commit().await?;
    spaces::set_awaiting(db, "photos", id, awaiting).await?;
    get(db, v, id).await
}

/// Add a photo (or a video, by the file's type) for a stored file and queue its thumbnail.
pub(crate) async fn insert(
    tx: &mut PgConnection,
    household_id: Uuid,
    file_id: Uuid,
    owner: Uuid,
    created_by: Option<Uuid>,
) -> Result<Uuid> {
    let id = new_id();
    sqlx::query(
        "INSERT INTO photos (id, household_id, file_id, space_id, created_by, kind)
         VALUES ($1, $2, $3, $4, $5,
                 (SELECT CASE WHEN mime LIKE 'video/%' THEN 'video' ELSE 'photo' END
                  FROM files WHERE id = $3))",
    )
    .bind(id)
    .bind(household_id)
    .bind(file_id)
    .bind(owner)
    .bind(created_by)
    .execute(&mut *tx)
    .await?;
    homy_jobs::enqueue(
        &mut *tx,
        homy_jobs::NewJob::new(THUMB_JOB, json!({ "photo_id": id })).household(household_id),
    )
    .await?;
    Ok(id)
}

pub async fn get(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Photo> {
    sqlx::query_as::<_, Photo>(&format!(
        "{SELECT} WHERE p.id = $1 AND p.household_id = $2 AND {}",
        Viewer::sql("p.space_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("photo"))
}

/// What a [`PhotoQuery`] keeps, as SQL over `photos p`. Binds, in order: household, family, owners,
/// album, month, nested.
fn timeline_filters(q: &PhotoQuery) -> String {
    format!(
        "p.household_id = $1 AND {}
           AND ($4::uuid IS NULL OR EXISTS (
                SELECT 1 FROM album_photos ap WHERE ap.photo_id = p.id
                  AND (ap.album_id = $4 OR ($6 AND ap.album_id IN ({})))))
           AND ($5::text IS NULL
                OR to_char(coalesce(p.taken_at, p.created_at), 'YYYY-MM') = $5)
           {}",
        Scope::sql("p.space_id", 2),
        albums::subtree(4),
        if q.hide_documents.unwrap_or(false) {
            "AND p.document_kind IS NULL"
        } else {
            ""
        }
    )
}

/// The member may see the album asked for, and the month is one.
async fn check_query(db: &PgPool, v: &Viewer, q: &PhotoQuery) -> Result<()> {
    if let Some(album) = q.album_id {
        spaces::visible_space(db, v, "albums", album).await?;
    }
    q.month.as_deref().map_or(Ok(()), check_month)
}

fn order(q: &PhotoQuery) -> &'static str {
    if q.oldest_first.unwrap_or(false) {
        "ASC"
    } else {
        "DESC"
    }
}

/// The timeline, newest first.
pub async fn list(db: &PgPool, v: &Viewer, q: PhotoQuery) -> Result<PhotoPage> {
    check_query(db, v, &q).await?;
    let Scope { family, owners } = v.scope(q.space);
    let filters = timeline_filters(&q);
    let order = order(&q);
    let nested = q.nested.unwrap_or(false);
    let items = sqlx::query_as::<_, Photo>(&format!(
        "{SELECT} WHERE {filters}
         ORDER BY coalesce(p.taken_at, p.created_at) {order}, p.id {order} LIMIT $7 OFFSET $8"
    ))
    .bind(v.household_id)
    .bind(family)
    .bind(&owners)
    .bind(q.album_id)
    .bind(&q.month)
    .bind(nested)
    .bind(q.limit.unwrap_or(120).clamp(1, 500))
    .bind(q.offset.unwrap_or(0).max(0))
    .fetch_all(db)
    .await?;
    let total: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM photos p WHERE {filters}"))
        .bind(v.household_id)
        .bind(family)
        .bind(&owners)
        .bind(q.album_id)
        .bind(&q.month)
        .bind(nested)
        .fetch_one(db)
        .await?;
    Ok(PhotoPage { items, total })
}

/// The sections of the timeline `q` lists, in its order: with their sizes, an app lays out the
/// whole timeline and loads only the photos on screen. Days are those of the time zone `tz`.
pub async fn sections(
    db: &PgPool,
    v: &Viewer,
    q: &PhotoQuery,
    group: SectionGroup,
    tz: Option<&str>,
) -> Result<Vec<PhotoSection>> {
    check_query(db, v, q).await?;
    let Scope { family, owners } = v.scope(q.space);
    let format = match group {
        SectionGroup::Day => "YYYY-MM-DD",
        SectionGroup::Month => "YYYY-MM",
        SectionGroup::Year => "YYYY",
    };
    Ok(sqlx::query_as(&format!(
        "SELECT to_char(coalesce(p.taken_at, p.created_at) AT TIME ZONE $7, '{format}') AS key,
                count(*) AS count, count(*) FILTER (WHERE p.kind = 'video') AS videos
         FROM photos p WHERE {} GROUP BY 1 ORDER BY 1 {}",
        timeline_filters(q),
        order(q)
    ))
    .bind(v.household_id)
    .bind(family)
    .bind(&owners)
    .bind(q.album_id)
    .bind(&q.month)
    .bind(q.nested.unwrap_or(false))
    .bind(tz.filter(|t| t.parse::<Tz>().is_ok()).unwrap_or("UTC"))
    .fetch_all(db)
    .await?)
}

/// How many photos each month has, newest month first.
pub async fn months(
    db: &PgPool,
    v: &Viewer,
    space: Option<SpaceFilter>,
) -> Result<Vec<MonthCount>> {
    let Scope { family, owners } = v.scope(space);
    Ok(sqlx::query_as(&format!(
        "SELECT to_char(coalesce(p.taken_at, p.created_at), 'YYYY-MM') AS month, count(*) AS count
         FROM photos p WHERE p.household_id = $1 AND {}
         GROUP BY 1 ORDER BY 1 DESC",
        Scope::sql("p.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(family)
    .bind(&owners)
    .fetch_all(db)
    .await?)
}

/// Photos taken on this day (month and day, in the member's time zone) in earlier years, newest
/// first. On 28 February of a common year, 29 February counts too.
pub async fn on_this_day(db: &PgPool, v: &Viewer, today: NaiveDate) -> Result<Vec<Photo>> {
    let tz = match v.user_id {
        Some(u) => crate::members::preferences(db, u).await?.time_zone,
        None => None,
    }
    .filter(|t| t.parse::<Tz>().is_ok())
    .unwrap_or_else(|| "UTC".into());
    let mut days = vec![today.format("%m-%d").to_string()];
    if days[0] == "02-28" && NaiveDate::from_ymd_opt(today.year(), 2, 29).is_none() {
        days.push("02-29".into());
    }
    let hidden = preferences::get(db, v).await?.hidden_people;
    let Scope { family, owners } = v.scope(None);
    Ok(sqlx::query_as(&format!(
        "{SELECT} WHERE p.household_id = $1 AND {}
           AND p.status = 'ready' AND p.taken_at IS NOT NULL
           AND to_char(p.taken_at AT TIME ZONE $4, 'MM-DD') = ANY($5)
           AND extract(year FROM p.taken_at AT TIME ZONE $4)::int < $6
           AND NOT EXISTS (SELECT 1 FROM photo_faces hf WHERE hf.photo_id = p.id
                           AND NOT hf.hidden AND hf.person_id = ANY($7))
         ORDER BY p.taken_at DESC LIMIT 12",
        Scope::sql("p.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(family)
    .bind(&owners)
    .bind(&tz)
    .bind(&days)
    .bind(today.year())
    .bind(&hidden)
    .fetch_all(db)
    .await?)
}

/// How many Family photos other members added in the last `days` days.
pub async fn new_family_photos(db: &PgPool, v: &Viewer, days: i32) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM photos
         WHERE household_id = $1 AND space_kind(space_id) = 'family' AND status = 'ready'
           AND created_by IS DISTINCT FROM $2
           AND created_at >= now() - make_interval(days => $3)",
    )
    .bind(v.household_id)
    .bind(v.user_id)
    .bind(days)
    .fetch_one(db)
    .await?)
}

/// Move a photo between the member's own space and the Family space.
pub async fn update(db: &PgPool, v: &Viewer, id: Uuid, input: UpdatePhoto) -> Result<Photo> {
    if let Some(space) = input.space {
        spaces::move_item(db, v, "photos", id, space).await?;
    }
    get(db, v, id).await
}

/// The photo got an edited picture in place of `old`: its thumbnail, its size and what was read of
/// it are made again. Returns the files made from the old one, to release.
pub(crate) async fn file_changed(
    tx: &mut PgConnection,
    household_id: Uuid,
    id: Uuid,
    old: Uuid,
) -> Result<Vec<Uuid>> {
    let made: (Option<Uuid>, Option<Uuid>) =
        sqlx::query_as("SELECT thumb_file_id, preview_file_id FROM photos WHERE id = $1")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    // Phones know the photo by the first file they sent. It isn't compressed after an edit, which
    // would lose quality once more.
    sqlx::query(
        "UPDATE photos p SET original_sha256 = coalesce(p.original_sha256, f.sha256),
                original_size = coalesce(p.original_size, f.size_bytes),
                compression = coalesce(p.compression, '{\"kept\": \"edited\"}'),
                thumb_file_id = NULL, preview_file_id = NULL, thumbhash = NULL,
                status = 'pending'
         FROM files f WHERE p.id = $1 AND f.id = $2",
    )
    .bind(id)
    .bind(old)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE device_assets SET file_id = (SELECT file_id FROM photos WHERE id = $2)
         WHERE file_id = $1",
    )
    .bind(old)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    homy_jobs::enqueue(
        &mut *tx,
        homy_jobs::NewJob::new(THUMB_JOB, json!({ "photo_id": id })).household(household_id),
    )
    .await?;
    Ok([made.0, made.1].into_iter().flatten().collect())
}

pub async fn delete(db: &PgPool, storage: &Stores, v: &Viewer, id: Uuid) -> Result<()> {
    spaces::editable_space(db, v, "photos", id).await?;
    type Deleted = (Uuid, Option<Uuid>, Option<Uuid>, Option<Uuid>, Option<Uuid>);
    let row: Option<Deleted> = sqlx::query_as(
        "DELETE FROM photos WHERE id = $1 AND household_id = $2
         RETURNING file_id, thumb_file_id, preview_file_id, motion_file_id, video_file_id",
    )
    .bind(id)
    .bind(v.household_id)
    .fetch_optional(db)
    .await?;
    let (file_id, thumb, preview, motion, video) = row.ok_or_else(|| Error::not_found("photo"))?;
    files::release(db, storage, file_id).await?;
    for derived in [thumb, preview, motion, video].into_iter().flatten() {
        files::release(db, storage, derived).await?;
    }
    Ok(())
}

/// Which image of a photo to send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rendition {
    /// The uploaded file, as is.
    Original,
    /// What a browser can show: the JPEG preview of a HEIC photo, else the original.
    View,
    /// The thumbnail (the view until the thumbnail exists).
    Thumbnail,
    /// A file any device opens: the JPEG of a HEIC photo, the H.264 copy of a video, else the
    /// original.
    Compatible,
}

/// A photo's image in the given rendition, and whether it is final: until the photo is processed,
/// the view and the thumbnail are stand-ins that must not be cached.
pub async fn content(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    id: Uuid,
    rendition: Rendition,
) -> Result<(FileContent, bool)> {
    spaces::visible_space(db, v, "photos", id).await?;
    let (file_id, thumb, preview, status, kind, copy): (
        Uuid,
        Option<Uuid>,
        Option<Uuid>,
        String,
        String,
        Option<Uuid>,
    ) = sqlx::query_as(
        "SELECT file_id, thumb_file_id, preview_file_id, status, kind, video_file_id
         FROM photos WHERE id = $1",
    )
    .bind(id)
    .fetch_one(db)
    .await?;
    // A video's image is its poster; without one (no ffmpeg) there is no image to show.
    if kind == "video"
        && matches!(rendition, Rendition::View | Rendition::Thumbnail)
        && preview.is_none()
    {
        return Err(Error::not_found("poster"));
    }
    let view = preview.unwrap_or(file_id);
    let file = match rendition {
        Rendition::Original => file_id,
        Rendition::View => view,
        Rendition::Thumbnail => thumb.unwrap_or(view),
        Rendition::Compatible if kind == "video" => copy.unwrap_or(file_id),
        Rendition::Compatible => view,
    };
    let fixed = rendition == Rendition::Original || status != "pending";
    Ok((
        files::content(db, storage, v.household_id, file).await?,
        fixed,
    ))
}

// ---------------------------------------------------------------- thumbnails

/// What the background job reads from an image.
#[derive(Debug, PartialEq)]
pub struct Processed {
    pub thumb: Vec<u8>,
    /// Its blur (see [`blur`]).
    pub thumbhash: String,
    /// A JPEG to show instead of an original browsers can't display (HEIC).
    pub preview: Option<Vec<u8>>,
    pub width: u32,
    pub height: u32,
    pub taken_at: Option<DateTime<Utc>>,
    /// Where it was taken (latitude, longitude), from EXIF GPS.
    pub gps: Option<(f64, f64)>,
}

/// Decode an image, turn it upright, and make a JPEG thumbnail (and for HEIC a full-size JPEG
/// preview); read when it was taken from EXIF (local time in `tz` unless EXIF gives the offset).
/// Blocking: HEIC goes through an external converter.
pub fn process_image(bytes: &[u8], mime: &str, tz: Tz) -> std::result::Result<Processed, String> {
    let exif = exif::Reader::new()
        .read_from_container(&mut Cursor::new(bytes))
        .ok();
    let heif = crate::heif::is_heif(mime);
    let img = upright(bytes, mime, exif.as_ref())?;
    let (width, height) = (img.width(), img.height());
    let thumb = shrink(&img, THUMB_SIZE).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80)
        .encode_image(&thumb)
        .map_err(|e| e.to_string())?;
    let preview = if heif {
        let mut p = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut p, 85)
            .encode_image(&shrink(&img, PREVIEW_SIZE).to_rgb8())
            .map_err(|e| e.to_string())?;
        Some(p)
    } else {
        None
    };
    let taken_at = exif.as_ref().and_then(|e| exif_date(e, tz));
    Ok(Processed {
        thumb: out,
        thumbhash: blur::thumbhash(&image::DynamicImage::ImageRgb8(thumb)),
        preview,
        width,
        height,
        taken_at,
        gps: exif.as_ref().and_then(exif_gps),
    })
}

/// Decode an image and turn it upright (EXIF orientation; HEIC through the converter, which
/// already applies its rotation). Blocking.
pub fn upright(
    bytes: &[u8],
    mime: &str,
    exif: Option<&exif::Exif>,
) -> std::result::Result<image::DynamicImage, String> {
    let heif = crate::heif::is_heif(mime);
    let mut img = if heif {
        image::load_from_memory(&crate::heif::to_jpeg(bytes)?).map_err(|e| e.to_string())?
    } else {
        image::load_from_memory(bytes).map_err(|e| e.to_string())?
    };
    if let Some(o) = exif
        .filter(|_| !heif)
        .and_then(|e| e.get_field(exif::Tag::Orientation, exif::In::PRIMARY))
        .and_then(|f| f.value.get_uint(0))
        .and_then(|o| image::metadata::Orientation::from_exif(o as u8))
    {
        img.apply_orientation(o);
    }
    Ok(img)
}

/// Read an EXIF block, when the file has one.
pub fn read_exif(bytes: &[u8]) -> Option<exif::Exif> {
    exif::Reader::new()
        .read_from_container(&mut Cursor::new(bytes))
        .ok()
}

/// Latitude and longitude from EXIF GPS (degrees, minutes, seconds and N/S, E/W).
fn exif_gps(e: &exif::Exif) -> Option<(f64, f64)> {
    let coord = |tag, reference, negative: u8| -> Option<f64> {
        let exif::Value::Rational(v) = &e.get_field(tag, exif::In::PRIMARY)?.value else {
            return None;
        };
        let part = |i: usize| v.get(i).map(|r| r.to_f64()).filter(|x| x.is_finite());
        let deg = part(0)? + part(1).unwrap_or(0.0) / 60.0 + part(2).unwrap_or(0.0) / 3600.0;
        let sign = match ascii(e, reference) {
            Some(r) if r.first() == Some(&negative) => -1.0,
            _ => 1.0,
        };
        Some(deg * sign)
    };
    let lat = coord(exif::Tag::GPSLatitude, exif::Tag::GPSLatitudeRef, b'S')?;
    let lon = coord(exif::Tag::GPSLongitude, exif::Tag::GPSLongitudeRef, b'W')?;
    // Cameras without a fix write 0, 0.
    let valid = (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon);
    (valid && (lat, lon) != (0.0, 0.0)).then_some((lat, lon))
}

/// Fit an image within `max`×`max`, never enlarging it.
fn shrink(img: &image::DynamicImage, max: u32) -> image::DynamicImage {
    if img.width() <= max && img.height() <= max {
        img.clone()
    } else {
        img.thumbnail(max, max)
    }
}

fn ascii(e: &exif::Exif, tag: exif::Tag) -> Option<Vec<u8>> {
    match &e.get_field(tag, exif::In::PRIMARY)?.value {
        exif::Value::Ascii(v) => v.first().cloned(),
        _ => None,
    }
}

fn exif_date(e: &exif::Exif, tz: Tz) -> Option<DateTime<Utc>> {
    let raw = ascii(e, exif::Tag::DateTimeOriginal).or_else(|| ascii(e, exif::Tag::DateTime))?;
    let mut d = exif::DateTime::from_ascii(&raw).ok()?;
    if let Some(off) = ascii(e, exif::Tag::OffsetTimeOriginal) {
        let _ = d.parse_offset(&off);
    }
    let naive = NaiveDate::from_ymd_opt(d.year.into(), d.month.into(), d.day.into())?.and_hms_opt(
        d.hour.into(),
        d.minute.into(),
        d.second.into(),
    )?;
    match d.offset {
        Some(m) => Some(DateTime::from_naive_utc_and_offset(
            naive - chrono::Duration::minutes(m.into()),
            Utc,
        )),
        None => tz
            .from_local_datetime(&naive)
            .earliest()
            .map(|t| t.with_timezone(&Utc)),
    }
}

/// Make a photo's thumbnail and fill in its size and date. A file that is not a readable image
/// marks the photo failed (no retry); storage errors are returned so the job retries.
pub async fn make_thumbnail(db: &PgPool, storage: &Stores, id: Uuid) -> Result<()> {
    #[derive(FromRow)]
    struct Row {
        household_id: Uuid,
        file_id: Uuid,
        space_id: Uuid,
        created_by: Option<Uuid>,
        status: String,
        kind: String,
        motion_file_id: Option<Uuid>,
        video_file_id: Option<Uuid>,
    }
    let row: Option<Row> = sqlx::query_as(
        "SELECT household_id, file_id, space_id, created_by, status, kind,
                motion_file_id, video_file_id
         FROM photos WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some(Row {
        household_id,
        file_id,
        space_id: owner,
        created_by: uploader,
        status,
        kind,
        motion_file_id,
        video_file_id,
    }) = row
    else {
        return Ok(());
    };
    if status != "ready" {
        if kind == "video" {
            make_video(db, storage, id, household_id, file_id, owner).await?;
        } else {
            make_still(db, storage, id, household_id, file_id, owner, uploader).await?;
        }
    }
    if let (Some(motion), None) = (motion_file_id, video_file_id) {
        make_motion(db, storage, id, household_id, motion, owner).await?;
    }
    Ok(())
}

/// Make a still's thumbnail (and HEIC preview) and read its EXIF.
async fn make_still(
    db: &PgPool,
    storage: &Stores,
    id: Uuid,
    household_id: Uuid,
    file_id: Uuid,
    owner: Uuid,
    uploader: Option<Uuid>,
) -> Result<()> {
    let tz = match uploader {
        Some(u) => crate::members::preferences(db, u)
            .await?
            .time_zone
            .and_then(|t| t.parse().ok())
            .unwrap_or(chrono_tz::UTC),
        None => chrono_tz::UTC,
    };
    let f = files::content(db, storage, household_id, file_id).await?;
    let processed = tokio::task::spawn_blocking(move || process_image(&f.bytes, &f.mime, tz))
        .await
        .map_err(Error::internal)?;
    let p = match processed {
        Ok(p) => p,
        Err(e) => {
            tracing::warn!(photo = %id, "cannot read image: {e}");
            return mark_failed(db, id).await;
        }
    };
    let thumb = files::store_derived(
        db,
        storage,
        household_id,
        owner,
        &format!("thumb-{id}.jpg"),
        "image/jpeg",
        Bytes::from(p.thumb),
    )
    .await?;
    let preview = match p.preview {
        Some(bytes) => Some(
            files::store_derived(
                db,
                storage,
                household_id,
                owner,
                &format!("view-{id}.jpg"),
                "image/jpeg",
                Bytes::from(bytes),
            )
            .await?,
        ),
        None => None,
    };
    sqlx::query(
        "UPDATE photos SET thumb_file_id = $2, width = $3, height = $4,
                taken_at = coalesce(taken_at, $5), preview_file_id = $6, thumbhash = $7,
                status = 'ready'
         WHERE id = $1",
    )
    .bind(id)
    .bind(thumb)
    .bind(p.width as i32)
    .bind(p.height as i32)
    .bind(p.taken_at)
    .bind(preview)
    .bind(p.thumbhash)
    .execute(db)
    .await?;
    set_location(db, id, p.gps).await?;
    // Its date is known now: into its sub-album, and on to its storage with the thumbnails.
    albums::apply_pattern(db, id).await?;
    crate::storage::place::relayout_item(db, household_id, "photos", id).await?;
    compression::queue(db, household_id, id).await?;
    analysis::enqueue(db, household_id, id).await
}

/// Record where a photo was taken and name the place (offline, see [`crate::places`]).
/// Where a member's new photo goes: their Photos choice, their default space, else the
/// household's default for photos.
async fn default_space(db: &PgPool, v: &Viewer) -> Result<Space> {
    let p = preferences::get(db, v).await?;
    preferences::upload_space(db, v, &p).await
}

async fn set_location(db: &PgPool, id: Uuid, at: Option<(f64, f64)>) -> Result<()> {
    let Some((lat, lon)) = at else {
        return Ok(());
    };
    let household_id: Uuid = sqlx::query_scalar("SELECT household_id FROM photos WHERE id = $1")
        .bind(id)
        .fetch_one(db)
        .await?;
    let place = match settings::get(db, household_id).await?.places {
        true => crate::places::nearest(lat, lon),
        false => None,
    };
    sqlx::query(
        "UPDATE photos SET lat = $2, lon = $3, place_city = $4, place_country = $5 WHERE id = $1",
    )
    .bind(id)
    .bind(lat)
    .bind(lon)
    .bind(place.as_ref().map(|p| &p.city))
    .bind(place.as_ref().map(|p| &p.country))
    .execute(db)
    .await?;
    Ok(())
}

/// The extension ffmpeg reads a stored video by.
fn video_ext(filename: &str) -> String {
    match filename.rsplit_once('.') {
        Some((_, e)) if !e.is_empty() && e.len() <= 5 => e.to_ascii_lowercase(),
        _ => "mp4".into(),
    }
}

/// Make a video's poster (its thumbnail and preview), read its size, length and date, and make a
/// copy browsers play when the original isn't one. Without ffmpeg the video is ready as is.
async fn make_video(
    db: &PgPool,
    storage: &Stores,
    id: Uuid,
    household_id: Uuid,
    file_id: Uuid,
    owner: Uuid,
) -> Result<()> {
    if !crate::video::available() {
        tracing::warn!(photo = %id, "no ffmpeg: the video gets no poster");
        sqlx::query("UPDATE photos SET status = 'ready' WHERE id = $1")
            .bind(id)
            .execute(db)
            .await?;
        albums::apply_pattern(db, id).await?;
        return crate::storage::place::relayout_item(db, household_id, "photos", id).await;
    }
    let f = files::content(db, storage, household_id, file_id).await?;
    let ext = video_ext(&f.filename);
    let convert = settings::get(db, household_id).await?.video_conversion;
    let processed = homy_jobs::blocking(move || {
        let v = crate::video::process(&f.bytes, &ext, convert)?;
        let still = process_image(&v.poster, "image/jpeg", chrono_tz::UTC)?;
        Ok::<_, String>((v, still))
    })
    .await
    .map_err(Error::internal)?;
    let (v, still) = match processed {
        Ok(p) => p,
        Err(e) => {
            tracing::warn!(photo = %id, "cannot read video: {e}");
            return mark_failed(db, id).await;
        }
    };
    let thumb = files::store_derived(
        db,
        storage,
        household_id,
        owner,
        &format!("thumb-{id}.jpg"),
        "image/jpeg",
        Bytes::from(still.thumb),
    )
    .await?;
    let poster = files::store_derived(
        db,
        storage,
        household_id,
        owner,
        &format!("poster-{id}.jpg"),
        "image/jpeg",
        Bytes::from(v.poster),
    )
    .await?;
    let playable = match v.playable {
        Some(mp4) => Some(
            files::store_derived(
                db,
                storage,
                household_id,
                owner,
                &format!("video-{id}.mp4"),
                "video/mp4",
                Bytes::from(mp4),
            )
            .await?,
        ),
        None => None,
    };
    sqlx::query(
        "UPDATE photos SET thumb_file_id = $2, preview_file_id = $3, video_file_id = $4,
                width = $5, height = $6, duration_ms = $7, taken_at = coalesce(taken_at, $8),
                thumbhash = $9, status = 'ready'
         WHERE id = $1",
    )
    .bind(id)
    .bind(thumb)
    .bind(poster)
    .bind(playable)
    .bind(v.probe.width.unwrap_or(still.width) as i32)
    .bind(v.probe.height.unwrap_or(still.height) as i32)
    .bind(v.probe.duration_ms)
    .bind(v.probe.taken_at)
    .bind(still.thumbhash)
    .execute(db)
    .await?;
    set_location(db, id, v.probe.location.or(still.gps)).await?;
    albums::apply_pattern(db, id).await?;
    crate::storage::place::relayout_item(db, household_id, "photos", id).await?;
    compression::queue(db, household_id, id).await?;
    analysis::enqueue(db, household_id, id).await
}

/// Read a Live Photo's motion and make a copy browsers play when needed.
async fn make_motion(
    db: &PgPool,
    storage: &Stores,
    id: Uuid,
    household_id: Uuid,
    motion: Uuid,
    owner: Uuid,
) -> Result<()> {
    if !crate::video::available() {
        return Ok(());
    }
    let f = files::content(db, storage, household_id, motion).await?;
    let ext = video_ext(&f.filename);
    let convert = settings::get(db, household_id).await?.video_conversion;
    let processed = homy_jobs::blocking(move || {
        let input = crate::video::Temp::with(&f.bytes, &ext)?;
        let probe = crate::video::probe(&input.0)?;
        let playable = crate::video::playable(&input.0, &probe, convert)?;
        Ok::<_, String>((probe, playable))
    })
    .await
    .map_err(Error::internal)?;
    let (probe, playable) = match processed {
        Ok(p) => p,
        Err(e) => {
            // The still is fine; the motion just plays where the browser can.
            tracing::warn!(photo = %id, "cannot read the Live Photo's motion: {e}");
            return Ok(());
        }
    };
    let playable = match playable {
        Some(mp4) => Some(
            files::store_derived(
                db,
                storage,
                household_id,
                owner,
                &format!("motion-{id}.mp4"),
                "video/mp4",
                Bytes::from(mp4),
            )
            .await?,
        ),
        None => None,
    };
    sqlx::query("UPDATE photos SET video_file_id = $2, duration_ms = $3 WHERE id = $1")
        .bind(id)
        .bind(playable)
        .bind(probe.duration_ms)
        .execute(db)
        .await?;
    crate::storage::place::relayout_item(db, household_id, "photos", id).await
}

/// Add the motion video of a Live Photo to its still: a member's upload of the `.MOV` an iPhone
/// pairs with a `.HEIC`.
pub async fn attach_motion(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    id: Uuid,
    input: NewPhoto,
) -> Result<Photo> {
    let owner = spaces::editable_space(db, v, "photos", id).await?;
    let (kind, old): (String, Option<Uuid>) =
        sqlx::query_as("SELECT kind, motion_file_id FROM photos WHERE id = $1")
            .bind(id)
            .fetch_one(db)
            .await?;
    if kind == "video" {
        return Err(Error::validation("a video can't have a Live Photo motion"));
    }
    let filename = files::clean_filename(&input.filename);
    let mime = files::guess_mime(&filename, input.mime.as_deref());
    if !crate::video::is_video(&mime) {
        return Err(Error::validation(
            "a Live Photo's motion is a MOV or MP4 video",
        ));
    }
    let file = files::store(
        db,
        storage,
        v.household_id,
        v.user_id,
        owner,
        &filename,
        Some(&mime),
        input.bytes,
    )
    .await?;
    let old_video: Option<Uuid> = sqlx::query_scalar(
        "UPDATE photos p SET kind = 'live', motion_file_id = $2, video_file_id = NULL,
                duration_ms = NULL
         FROM photos old WHERE old.id = p.id AND p.id = $1
         RETURNING old.video_file_id",
    )
    .bind(id)
    .bind(file)
    .fetch_one(db)
    .await?;
    for f in [old, old_video].into_iter().flatten() {
        files::release(db, storage, f).await?;
    }
    homy_jobs::enqueue(
        db,
        homy_jobs::NewJob::new(THUMB_JOB, json!({ "photo_id": id })).household(v.household_id),
    )
    .await?;
    get(db, v, id).await
}

/// The file a video or a Live Photo's motion plays from: the browser-friendly copy when there
/// is one.
async fn playable_file(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<Uuid> {
    let row: Option<(String, Uuid, Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "SELECT kind, file_id, motion_file_id, video_file_id FROM photos
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .fetch_optional(db)
    .await?;
    match row {
        Some((kind, file, _, copy)) if kind == "video" => Ok(copy.unwrap_or(file)),
        Some((kind, _, Some(motion), copy)) if kind == "live" => Ok(copy.unwrap_or(motion)),
        _ => Err(Error::not_found("video")),
    }
}

fn stream_message(household_id: Uuid, id: Uuid, expires: i64) -> String {
    format!("video:{household_id}:{id}:{expires}")
}

/// A link that plays a video the member can see without a session, for a few hours: a `<video>`
/// element can't send the session's header.
pub async fn stream_link(
    db: &PgPool,
    stores: &Stores,
    v: &Viewer,
    id: Uuid,
    now: DateTime<Utc>,
) -> Result<String> {
    spaces::visible_space(db, v, "photos", id).await?;
    playable_file(db, v.household_id, id).await?;
    let expires = (now + chrono::Duration::hours(STREAM_LINK_HOURS)).timestamp();
    let sig = stores
        .key()
        .sign(&stream_message(v.household_id, id, expires));
    Ok(format!(
        "/api/photos/{id}/video?h={}&e={expires}&s={sig}",
        v.household_id
    ))
}

/// Part of a video, for a link made by [`stream_link`] that hasn't expired.
#[allow(clippy::too_many_arguments)]
pub async fn stream(
    db: &PgPool,
    stores: &Stores,
    household_id: Uuid,
    id: Uuid,
    expires: i64,
    signature: &str,
    now: DateTime<Utc>,
    range: Option<(u64, Option<u64>)>,
) -> Result<files::FileRange> {
    if expires < now.timestamp()
        || !stores
            .key()
            .verify(&stream_message(household_id, id, expires), signature)
    {
        return Err(Error::Forbidden("this video link has expired".into()));
    }
    let file = playable_file(db, household_id, id).await?;
    let (start, end, max) = match range {
        Some((start, end)) => (start, end, STREAM_CHUNK),
        // A whole file, for players that don't ask for ranges.
        None => (0, None, u64::MAX),
    };
    files::content_range(db, stores, household_id, file, start, end, max).await
}

pub async fn mark_failed(db: &PgPool, id: Uuid) -> Result<()> {
    sqlx::query("UPDATE photos SET status = 'failed' WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    // Filed by the date it was added, as no other is known.
    albums::apply_pattern(db, id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img: ImageBuffer<Rgb<u8>, _> = ImageBuffer::from_pixel(w, h, Rgb([200, 120, 40]));
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn thumbnails_keep_the_aspect_ratio() {
        let p = process_image(&png(1600, 900), "image/png", chrono_tz::UTC).unwrap();
        assert_eq!((p.width, p.height), (1600, 900));
        let t = image::load_from_memory(&p.thumb).unwrap();
        assert_eq!((t.width(), t.height()), (512, 288));
        assert_eq!(p.taken_at, None);
    }

    #[test]
    fn the_blur_has_the_colors_and_the_shape_of_the_photo() {
        use base64::Engine;
        let p = process_image(&png(1600, 900), "image/png", chrono_tz::UTC).unwrap();
        let hash = base64::engine::general_purpose::STANDARD
            .decode(&p.thumbhash)
            .unwrap();
        assert!(hash.len() <= 25, "{}", hash.len());
        let (r, g, b, a) = thumbhash::thumb_hash_to_average_rgba(&hash).unwrap();
        for (is, was) in [(r, 200.0), (g, 120.0), (b, 40.0), (a, 255.0)] {
            assert!((is * 255.0 - was).abs() < 12.0, "{is} for {was}");
        }
        let ratio = thumbhash::thumb_hash_to_approximate_aspect_ratio(&hash).unwrap();
        assert!((ratio - 16.0 / 9.0).abs() < 0.3, "{ratio}");
    }

    /// A little-endian TIFF block with Orientation and DateTime.
    fn exif_block(date: &str, orientation: u16) -> Vec<u8> {
        let mut t = b"II".to_vec();
        t.extend(42u16.to_le_bytes());
        t.extend(8u32.to_le_bytes());
        t.extend(2u16.to_le_bytes());
        // Orientation, SHORT, 1 value.
        t.extend(0x0112u16.to_le_bytes());
        t.extend(3u16.to_le_bytes());
        t.extend(1u32.to_le_bytes());
        t.extend(orientation.to_le_bytes());
        t.extend([0, 0]);
        // DateTime, ASCII, 20 bytes at offset 38.
        t.extend(0x0132u16.to_le_bytes());
        t.extend(2u16.to_le_bytes());
        t.extend(20u32.to_le_bytes());
        t.extend(38u32.to_le_bytes());
        t.extend(0u32.to_le_bytes());
        t.extend(date.as_bytes());
        t.push(0);
        t
    }

    fn jpeg_with_exif(w: u32, h: u32, exif: Vec<u8>) -> Vec<u8> {
        use image::ImageEncoder;
        let img: ImageBuffer<Rgb<u8>, _> = ImageBuffer::from_pixel(w, h, Rgb([40, 120, 200]));
        let mut out = Vec::new();
        let mut enc = image::codecs::jpeg::JpegEncoder::new(&mut out);
        enc.set_exif_metadata(exif).unwrap();
        enc.write_image(&img, w, h, image::ExtendedColorType::Rgb8)
            .unwrap();
        out
    }

    #[test]
    fn exif_date_and_orientation() {
        let bytes = jpeg_with_exif(1600, 900, exif_block("2024:07:14 18:30:00", 6));
        let p = process_image(&bytes, "image/jpeg", chrono_tz::Europe::Zurich).unwrap();
        // Orientation 6 is rotated a quarter turn: the upright photo is portrait.
        assert_eq!((p.width, p.height), (900, 1600));
        assert_eq!(
            p.taken_at.unwrap().to_rfc3339(),
            "2024-07-14T16:30:00+00:00"
        );
    }

    /// A little-endian TIFF block with only GPS: 46°12'15.84" N, 6°8'35.52" W.
    fn gps_block(lat_ref: u8, lon_ref: u8) -> Vec<u8> {
        let mut t = b"II".to_vec();
        t.extend(42u16.to_le_bytes());
        t.extend(8u32.to_le_bytes());
        // IFD0: one entry, the GPS IFD at 26.
        t.extend(1u16.to_le_bytes());
        t.extend(0x8825u16.to_le_bytes());
        t.extend(4u16.to_le_bytes());
        t.extend(1u32.to_le_bytes());
        t.extend(26u32.to_le_bytes());
        t.extend(0u32.to_le_bytes());
        // GPS IFD: four entries; the rationals at 80 and 104.
        t.extend(4u16.to_le_bytes());
        for (tag, kind, count, value) in [
            (1u16, 2u16, 2u32, u32::from_le_bytes([lat_ref, 0, 0, 0])),
            (2, 5, 3, 80),
            (3, 2, 2, u32::from_le_bytes([lon_ref, 0, 0, 0])),
            (4, 5, 3, 104),
        ] {
            t.extend(tag.to_le_bytes());
            t.extend(kind.to_le_bytes());
            t.extend(count.to_le_bytes());
            t.extend(value.to_le_bytes());
        }
        t.extend(0u32.to_le_bytes());
        for (n, d) in [(46, 1), (12, 1), (1584, 100), (6, 1), (8, 1), (3552, 100)] {
            t.extend((n as u32).to_le_bytes());
            t.extend((d as u32).to_le_bytes());
        }
        t
    }

    #[test]
    fn exif_gps() {
        let p = process_image(
            &jpeg_with_exif(64, 48, gps_block(b'N', b'W')),
            "image/jpeg",
            chrono_tz::UTC,
        )
        .unwrap();
        let (lat, lon) = p.gps.unwrap();
        assert!(
            (lat - 46.2044).abs() < 1e-4 && (lon + 6.1432).abs() < 1e-4,
            "{lat} {lon}"
        );
        let p = process_image(
            &jpeg_with_exif(64, 48, gps_block(b'S', b'E')),
            "image/jpeg",
            chrono_tz::UTC,
        )
        .unwrap();
        assert!(p.gps.unwrap().0 < 0.0 && p.gps.unwrap().1 > 0.0);
        assert_eq!(
            process_image(&png(10, 10), "image/png", chrono_tz::UTC)
                .unwrap()
                .gps,
            None
        );
    }

    #[test]
    fn not_an_image() {
        assert!(process_image(b"hello", "image/png", chrono_tz::UTC).is_err());
    }

    #[test]
    fn months_are_checked() {
        assert!(check_month("2026-12").is_ok());
        assert!(check_month("2026-13").is_err());
        assert!(check_month("12/2026").is_err());
    }

    #[test]
    fn heic_gets_a_jpeg_preview() {
        let p = match process_image(crate::heif::SAMPLE, "image/heic", chrono_tz::UTC) {
            Ok(p) => p,
            Err(e) if std::env::var_os("CI").is_none() => return eprintln!("skipped: {e}"),
            Err(e) => panic!("{e}"),
        };
        assert_eq!((p.width, p.height), (96, 64));
        let view = image::load_from_memory(p.preview.as_deref().unwrap()).unwrap();
        assert_eq!((view.width(), view.height()), (96, 64));
        assert!(
            process_image(&png(10, 10), "image/png", chrono_tz::UTC)
                .unwrap()
                .preview
                .is_none()
        );
    }
}
