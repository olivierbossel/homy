//! Photos: a timeline of the household's photos (Family and each member's own), thumbnails made in
//! the background with the date read from EXIF, and albums.

pub mod tools;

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

/// Job kind that makes a photo's thumbnail and reads its EXIF date.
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

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Photo {
    pub id: Uuid,
    /// The member whose own space holds it; `None` for the Family space.
    pub owner_id: Option<Uuid>,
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
}

impl Photo {
    /// The date the timeline sorts by.
    pub fn when(&self) -> DateTime<Utc> {
        self.taken_at.unwrap_or(self.created_at)
    }
}

const SELECT: &str = "SELECT p.id, p.owner_id, (p.family_requested_at IS NOT NULL) AS awaiting_approval, p.status, p.taken_at, p.width, p.height, \
     f.filename, f.mime, f.size_bytes, p.created_at FROM photos p JOIN files f ON f.id = p.file_id";

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PhotoQuery {
    #[param(inline)]
    pub space: Option<SpaceFilter>,
    pub album_id: Option<Uuid>,
    /// `YYYY-MM`: only photos of that month.
    pub month: Option<String>,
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

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Album {
    pub id: Uuid,
    pub owner_id: Option<Uuid>,
    pub name: String,
    pub photo_count: i64,
    /// The newest photo, shown as the cover.
    pub cover_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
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

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewAlbum {
    pub name: String,
    /// Defaults to the Family.
    pub space: Option<Space>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateAlbum {
    pub name: Option<String>,
    pub space: Option<Space>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AlbumPhotos {
    pub photo_ids: Vec<Uuid>,
}

fn is_image(mime: &str) -> bool {
    IMAGE_TYPES.contains(&mime)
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
    if !is_image(&mime) {
        return Err(Error::validation(
            "Photos takes JPEG, PNG, WebP or HEIC images. Other files belong in Documents.",
        ));
    }
    let space = match input.space {
        Some(s) => s,
        None => spaces::default_space(db, v.user_id).await?,
    };
    let (owner, awaiting) = spaces::place(db, v.household_id, v.user_id, space).await?;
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

/// Add a photo for a stored file and queue its thumbnail.
pub(crate) async fn insert(
    tx: &mut PgConnection,
    household_id: Uuid,
    file_id: Uuid,
    owner: Option<Uuid>,
    created_by: Option<Uuid>,
) -> Result<Uuid> {
    let id = new_id();
    sqlx::query(
        "INSERT INTO photos (id, household_id, file_id, owner_id, created_by)
         VALUES ($1, $2, $3, $4, $5)",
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
        Viewer::sql("p.owner_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("photo"))
}

/// The timeline, newest first.
pub async fn list(db: &PgPool, v: &Viewer, q: PhotoQuery) -> Result<PhotoPage> {
    if let Some(album) = q.album_id {
        spaces::visible_owner(db, v, "albums", album).await?;
    }
    if let Some(m) = &q.month {
        check_month(m)?;
    }
    let Scope { family, owners } = v.scope(q.space);
    let filters = format!(
        "p.household_id = $1 AND {}
           AND ($4::uuid IS NULL OR EXISTS (
                SELECT 1 FROM album_photos ap WHERE ap.album_id = $4 AND ap.photo_id = p.id))
           AND ($5::text IS NULL
                OR to_char(coalesce(p.taken_at, p.created_at), 'YYYY-MM') = $5)",
        Scope::sql("p.owner_id", 2)
    );
    let items = sqlx::query_as::<_, Photo>(&format!(
        "{SELECT} WHERE {filters}
         ORDER BY coalesce(p.taken_at, p.created_at) DESC, p.id DESC LIMIT $6 OFFSET $7"
    ))
    .bind(v.household_id)
    .bind(family)
    .bind(&owners)
    .bind(q.album_id)
    .bind(&q.month)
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
        .fetch_one(db)
        .await?;
    Ok(PhotoPage { items, total })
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
        Scope::sql("p.owner_id", 2)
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
    let Scope { family, owners } = v.scope(None);
    Ok(sqlx::query_as(&format!(
        "{SELECT} WHERE p.household_id = $1 AND {}
           AND p.status = 'ready' AND p.taken_at IS NOT NULL
           AND to_char(p.taken_at AT TIME ZONE $4, 'MM-DD') = ANY($5)
           AND extract(year FROM p.taken_at AT TIME ZONE $4)::int < $6
         ORDER BY p.taken_at DESC LIMIT 12",
        Scope::sql("p.owner_id", 2)
    ))
    .bind(v.household_id)
    .bind(family)
    .bind(&owners)
    .bind(&tz)
    .bind(&days)
    .bind(today.year())
    .fetch_all(db)
    .await?)
}

/// Move a photo between the member's own space and the Family space.
pub async fn update(db: &PgPool, v: &Viewer, id: Uuid, input: UpdatePhoto) -> Result<Photo> {
    if let Some(space) = input.space {
        spaces::move_owner(db, v, "photos", id, space).await?;
    }
    get(db, v, id).await
}

pub async fn delete(db: &PgPool, storage: &Stores, v: &Viewer, id: Uuid) -> Result<()> {
    spaces::visible_owner(db, v, "photos", id).await?;
    let row: Option<(Uuid, Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "DELETE FROM photos WHERE id = $1 AND household_id = $2
         RETURNING file_id, thumb_file_id, preview_file_id",
    )
    .bind(id)
    .bind(v.household_id)
    .fetch_optional(db)
    .await?;
    let (file_id, thumb, preview) = row.ok_or_else(|| Error::not_found("photo"))?;
    files::release(db, storage, file_id).await?;
    for derived in [thumb, preview].into_iter().flatten() {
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
    spaces::visible_owner(db, v, "photos", id).await?;
    let (file_id, thumb, preview, status): (Uuid, Option<Uuid>, Option<Uuid>, String) =
        sqlx::query_as(
            "SELECT file_id, thumb_file_id, preview_file_id, status FROM photos WHERE id = $1",
        )
        .bind(id)
        .fetch_one(db)
        .await?;
    let view = preview.unwrap_or(file_id);
    let file = match rendition {
        Rendition::Original => file_id,
        Rendition::View => view,
        Rendition::Thumbnail => thumb.unwrap_or(view),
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
    /// A JPEG to show instead of an original browsers can't display (HEIC).
    pub preview: Option<Vec<u8>>,
    pub width: u32,
    pub height: u32,
    pub taken_at: Option<DateTime<Utc>>,
}

/// Decode an image, turn it upright, and make a JPEG thumbnail (and for HEIC a full-size JPEG
/// preview); read when it was taken from EXIF (local time in `tz` unless EXIF gives the offset).
/// Blocking: HEIC goes through an external converter.
pub fn process_image(bytes: &[u8], mime: &str, tz: Tz) -> std::result::Result<Processed, String> {
    let exif = exif::Reader::new()
        .read_from_container(&mut Cursor::new(bytes))
        .ok();
    let heif = crate::heif::is_heif(mime);
    let mut img = if heif {
        // The converter already applies the HEIF rotation.
        image::load_from_memory(&crate::heif::to_jpeg(bytes)?).map_err(|e| e.to_string())?
    } else {
        image::load_from_memory(bytes).map_err(|e| e.to_string())?
    };
    if let Some(o) = exif
        .as_ref()
        .filter(|_| !heif)
        .and_then(|e| e.get_field(exif::Tag::Orientation, exif::In::PRIMARY))
        .and_then(|f| f.value.get_uint(0))
        .and_then(|o| image::metadata::Orientation::from_exif(o as u8))
    {
        img.apply_orientation(o);
    }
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
        preview,
        width,
        height,
        taken_at,
    })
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
        owner_id: Option<Uuid>,
        created_by: Option<Uuid>,
        status: String,
    }
    let row: Option<Row> = sqlx::query_as(
        "SELECT household_id, file_id, owner_id, created_by, status FROM photos WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some(Row {
        household_id,
        file_id,
        owner_id: owner,
        created_by: uploader,
        status,
    }) = row
    else {
        return Ok(());
    };
    if status == "ready" {
        return Ok(());
    }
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
                taken_at = coalesce(taken_at, $5), preview_file_id = $6, status = 'ready'
         WHERE id = $1",
    )
    .bind(id)
    .bind(thumb)
    .bind(p.width as i32)
    .bind(p.height as i32)
    .bind(p.taken_at)
    .bind(preview)
    .execute(db)
    .await?;
    // Its date is known now: on to its storage, with the thumbnails.
    crate::storage::place::relayout_item(db, household_id, "photos", id).await
}

pub async fn mark_failed(db: &PgPool, id: Uuid) -> Result<()> {
    sqlx::query("UPDATE photos SET status = 'failed' WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------- albums

/// Albums with the count and cover of the photos the viewer can see (`$n` binds the viewer).
fn album_select(n: usize) -> String {
    let visible = Viewer::sql("p.owner_id", n);
    format!(
        "SELECT a.id, a.owner_id, a.name, a.created_at,
           (SELECT count(*) FROM album_photos ap JOIN photos p ON p.id = ap.photo_id
             WHERE ap.album_id = a.id AND {visible}) AS photo_count,
           (SELECT p.id FROM album_photos ap JOIN photos p ON p.id = ap.photo_id
             WHERE ap.album_id = a.id AND {visible}
             ORDER BY coalesce(p.taken_at, p.created_at) DESC LIMIT 1) AS cover_id
         FROM albums a"
    )
}

/// Albums the member can see: the Family's first, then by name.
pub async fn albums(db: &PgPool, v: &Viewer) -> Result<Vec<Album>> {
    Ok(sqlx::query_as(&format!(
        "{} WHERE a.household_id = $1 AND {}
         ORDER BY a.owner_id IS NOT NULL, lower(a.name)",
        album_select(2),
        Viewer::sql("a.owner_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_all(db)
    .await?)
}

pub async fn album(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Album> {
    sqlx::query_as(&format!(
        "{} WHERE a.id = $1 AND a.household_id = $2 AND {}",
        album_select(3),
        Viewer::sql("a.owner_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("album"))
}

fn album_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(Error::validation(
            "an album needs a name of up to 80 characters",
        ));
    }
    Ok(name.to_string())
}

pub async fn create_album(db: &PgPool, v: &Viewer, input: NewAlbum) -> Result<Album> {
    let name = album_name(&input.name)?;
    let id = new_id();
    sqlx::query(
        "INSERT INTO albums (id, household_id, owner_id, name, created_by)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(v.owner_for(input.space.unwrap_or_default()))
    .bind(&name)
    .bind(v.user_id)
    .execute(db)
    .await?;
    album(db, v, id).await
}

pub async fn update_album(db: &PgPool, v: &Viewer, id: Uuid, input: UpdateAlbum) -> Result<Album> {
    spaces::visible_owner(db, v, "albums", id).await?;
    if let Some(name) = &input.name {
        sqlx::query("UPDATE albums SET name = $2 WHERE id = $1")
            .bind(id)
            .bind(album_name(name)?)
            .execute(db)
            .await?;
    }
    if let Some(space) = input.space {
        spaces::move_owner(db, v, "albums", id, space).await?;
    }
    album(db, v, id).await
}

/// Delete an album; its photos stay in the timeline.
pub async fn delete_album(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    spaces::visible_owner(db, v, "albums", id).await?;
    sqlx::query("DELETE FROM albums WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Add photos the member can see to an album (already there is fine).
pub async fn add_to_album(db: &PgPool, v: &Viewer, id: Uuid, input: AlbumPhotos) -> Result<Album> {
    spaces::visible_owner(db, v, "albums", id).await?;
    let added = sqlx::query(&format!(
        "INSERT INTO album_photos (album_id, photo_id)
         SELECT $1, p.id FROM photos p
          WHERE p.id = ANY($2) AND p.household_id = $3 AND {}
         ON CONFLICT DO NOTHING",
        Viewer::sql("p.owner_id", 4)
    ))
    .bind(id)
    .bind(&input.photo_ids)
    .bind(v.household_id)
    .bind(v.bind())
    .execute(db)
    .await?;
    tracing::debug!(album = %id, added = added.rows_affected(), "photos added");
    album(db, v, id).await
}

pub async fn remove_from_album(db: &PgPool, v: &Viewer, id: Uuid, photo_id: Uuid) -> Result<Album> {
    spaces::visible_owner(db, v, "albums", id).await?;
    sqlx::query("DELETE FROM album_photos WHERE album_id = $1 AND photo_id = $2")
        .bind(id)
        .bind(photo_id)
        .execute(db)
        .await?;
    album(db, v, id).await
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
