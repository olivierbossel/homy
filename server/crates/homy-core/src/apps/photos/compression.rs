//! Compressed storage: when the household stores photos compressed, each new photo or video is
//! re-encoded once it is ready, and the owner can compress the library already there. The
//! compressed file replaces the original (only when smaller); the original's hash and size stay,
//! so phones still recognise it.

use super::settings;
use crate::compress::{self, Compression, Encoders, StorageMode};
use crate::error::{Error, Result};
use crate::files;
use crate::storage::Stores;
use crate::video;
use bytes::Bytes;
use serde::Serialize;
use serde_json::json;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

/// Compress one photo or video.
pub const COMPRESS_JOB: &str = "photo.compress";
/// Compress the next photos of the library, then queue itself again.
pub const LIBRARY_JOB: &str = "photos.compress";
/// Photos a library job compresses before queueing the next.
const BATCH: i64 = 10;
/// Photos measured for an estimate.
const SAMPLE_PHOTOS: i64 = 5;

/// The photos waiting for compression: ready, not yet compressed, and videos only with ffmpeg.
fn waiting_sql() -> &'static str {
    "p.status = 'ready' AND p.compression IS NULL AND (p.kind <> 'video' OR $2)"
}

/// Queue a new photo's compression when the household stores photos compressed.
pub async fn queue(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<()> {
    let s = settings::get(db, household_id).await?;
    if s.compression.mode != StorageMode::Compressed {
        return Ok(());
    }
    homy_jobs::enqueue(
        db,
        homy_jobs::NewJob::new(COMPRESS_JOB, json!({ "photo_id": id })).household(household_id),
    )
    .await?;
    Ok(())
}

#[derive(FromRow)]
struct Row {
    household_id: Uuid,
    file_id: Uuid,
    kind: String,
    space_id: Uuid,
    created_by: Option<Uuid>,
    preview_file_id: Option<Uuid>,
    video_file_id: Option<Uuid>,
    sha256: String,
    size_bytes: i64,
    filename: String,
    mime: String,
}

/// What compressing one photo did.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Stored compressed; the bytes saved.
    Saved(i64),
    /// Kept as it was: compressing it wasn't smaller.
    Kept,
    /// Already compressed, not ready, gone, or the household stores originals.
    Skipped,
}

/// Compress one photo or video with the household's settings and replace its file. A file that
/// can't be compressed is marked so it isn't tried again, and the error is returned.
pub async fn compress(db: &PgPool, storage: &Stores, id: Uuid) -> Result<Outcome> {
    compress_with(db, storage, id, false).await
}

/// Ask for one photo or video to be compressed now, with the household's compression settings,
/// even when the household stores originals (owner and admins choose it from the photo's menu).
pub async fn request(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<()> {
    let row: Option<(String, String, bool)> = sqlx::query_as(
        "SELECT kind, status, compression IS NOT NULL FROM photos
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .fetch_optional(db)
    .await?;
    let Some((kind, status, done)) = row else {
        return Err(Error::not_found("photo"));
    };
    if done {
        return Err(Error::Conflict("this photo is already compressed".into()));
    }
    if status != "ready" {
        return Err(Error::Conflict(
            "this photo is still being processed".into(),
        ));
    }
    if kind == "video" && !video::available() {
        return Err(Error::validation(
            "this server can't compress videos (no ffmpeg)",
        ));
    }
    homy_jobs::enqueue(
        db,
        homy_jobs::NewJob::new(COMPRESS_JOB, json!({ "photo_id": id, "force": true }))
            .household(household_id)
            .requested(),
    )
    .await?;
    Ok(())
}

/// Compress one photo; `force` does it even when the household stores originals. A Live Photo's
/// motion is compressed with the video settings too, whether its still got smaller or not.
pub async fn compress_with(
    db: &PgPool,
    storage: &Stores,
    id: Uuid,
    force: bool,
) -> Result<Outcome> {
    let still = compress_still(db, storage, id, force).await?;
    if still == Outcome::Skipped {
        return Ok(still);
    }
    let motion = compress_motion(db, storage, id).await?;
    Ok(match (still, motion) {
        (Outcome::Saved(a), b) => Outcome::Saved(a + b),
        (_, b) if b > 0 => Outcome::Saved(b),
        (o, _) => o,
    })
}

#[derive(FromRow)]
struct MotionRow {
    household_id: Uuid,
    motion: Uuid,
    copy: Option<Uuid>,
    owner: Uuid,
    created_by: Option<Uuid>,
    sha256: String,
    size: i64,
    filename: String,
    mime: String,
}

/// Compress a Live Photo's motion with the household's video settings, when it gets smaller.
/// Its original hash is kept, so a phone sending the motion again is still recognised. Returns
/// the bytes saved (0 for anything but a Live Photo, without ffmpeg, or when it isn't smaller).
async fn compress_motion(db: &PgPool, storage: &Stores, id: Uuid) -> Result<i64> {
    let row: Option<MotionRow> = sqlx::query_as(
        "SELECT p.household_id, p.motion_file_id AS motion, p.video_file_id AS copy,
                p.space_id AS owner, p.created_by, f.sha256, f.size_bytes AS size, f.filename,
                f.mime
         FROM photos p JOIN files f ON f.id = p.motion_file_id
         WHERE p.id = $1 AND p.kind = 'live'
           AND NOT coalesce(p.compression ? 'motion_sha256', false)",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some(MotionRow {
        household_id,
        motion,
        copy,
        owner,
        created_by,
        sha256,
        size,
        filename,
        mime,
    }) = row
    else {
        return Ok(0);
    };
    if !video::available() {
        return Ok(0);
    }
    let s = settings::get(db, household_id).await?;
    let c = s.compression;
    let original = files::content(db, storage, household_id, motion).await?;
    let encoded = match encode(original.bytes, "video".into(), mime, &filename, &c).await {
        Ok(e) => e,
        Err(e) => {
            tracing::warn!(photo = %id, "could not compress the motion: {e}");
            return Ok(0);
        }
    };
    let Some(e) = encoded else {
        return Ok(0);
    };
    let saved = size - e.bytes.len() as i64;
    let stem = filename
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(&filename);
    // HEVC motion needs a copy browsers play, when the household makes them; H.264 plays as is.
    let h264 = c.video_codec == compress::VideoCodec::H264;
    let new_copy = if !h264 && s.video_conversion {
        let bytes = e.bytes.clone();
        let mp4 = homy_jobs::blocking(move || -> std::result::Result<_, String> {
            let t = video::Temp::with(&bytes, "mp4")?;
            let probe = video::probe(&t.0)?;
            video::playable(&t.0, &probe, true)
        })
        .await
        .map_err(Error::internal)?
        .map_err(Error::Internal)?;
        match mp4 {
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
        }
    } else {
        None
    };
    let new_motion = files::store(
        db,
        storage,
        household_id,
        created_by,
        owner,
        &format!("{stem}.{}", e.ext),
        Some(e.mime),
        Bytes::from(e.bytes),
    )
    .await?;
    // The old playable copy goes when the motion plays as is, or when a new copy replaces it.
    let drop_copy = h264 || new_copy.is_some();
    let mut tx = db.begin().await?;
    sqlx::query(
        "UPDATE photos SET motion_file_id = $2,
                video_file_id = CASE WHEN $3 THEN $4 ELSE video_file_id END,
                compression = coalesce(compression, '{}'::jsonb)
                    || jsonb_build_object(
                         'motion_sha256', $5::text,
                         'saved', coalesce((compression->>'saved')::bigint, 0) + $6)
         WHERE id = $1",
    )
    .bind(id)
    .bind(new_motion)
    .bind(drop_copy)
    .bind(new_copy)
    .bind(&sha256)
    .bind(saved)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE device_assets SET file_id = $2 WHERE file_id = $1")
        .bind(motion)
        .bind(new_motion)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    files::release(db, storage, motion).await?;
    if drop_copy && let Some(v) = copy {
        files::release(db, storage, v).await?;
    }
    tracing::info!(photo = %id, saved, "live photo motion compressed");
    Ok(saved)
}

/// Compress a photo's file (a Live Photo's still).
async fn compress_still(db: &PgPool, storage: &Stores, id: Uuid, force: bool) -> Result<Outcome> {
    let row: Option<Row> = sqlx::query_as(
        "SELECT p.household_id, p.file_id, p.kind, p.space_id, p.created_by, p.preview_file_id,
                p.video_file_id, f.sha256, f.size_bytes, f.filename, f.mime
         FROM photos p JOIN files f ON f.id = p.file_id
         WHERE p.id = $1 AND p.status = 'ready' AND p.compression IS NULL",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some(row) = row else {
        return Ok(Outcome::Skipped);
    };
    let c = settings::get(db, row.household_id).await?.compression;
    if (!force && c.mode != StorageMode::Compressed) || (row.kind == "video" && !video::available())
    {
        return Ok(Outcome::Skipped);
    }
    let original = files::content(db, storage, row.household_id, row.file_id).await?;
    let encoded = encode(
        original.bytes,
        row.kind.clone(),
        row.mime.clone(),
        &row.filename,
        &c,
    )
    .await;
    let encoded = match encoded {
        Ok(e) => e,
        Err(e) => {
            mark(db, id, json!({ "kept": "error", "error": e })).await?;
            return Err(Error::Internal(format!("could not compress: {e}")));
        }
    };
    let Some(e) = encoded else {
        mark(db, id, json!({ "kept": "larger" })).await?;
        return Ok(Outcome::Kept);
    };
    let saved = row.size_bytes - e.bytes.len() as i64;
    let stem = row
        .filename
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(&row.filename);
    let name = format!("{stem}.{}", e.ext);
    // A video that is now HEVC still needs a copy browsers play, when the household makes them.
    let copy = if row.kind == "video"
        && c.video_codec == compress::VideoCodec::Hevc
        && row.video_file_id.is_none()
        && settings::get(db, row.household_id).await?.video_conversion
    {
        let bytes = e.bytes.clone();
        let mp4 = homy_jobs::blocking(move || -> std::result::Result<_, String> {
            let t = video::Temp::with(&bytes, "mp4")?;
            let probe = video::probe(&t.0)?;
            video::playable(&t.0, &probe, true)
        })
        .await
        .map_err(Error::internal)?
        .map_err(Error::Internal)?;
        match mp4 {
            Some(mp4) => Some(
                files::store_derived(
                    db,
                    storage,
                    row.household_id,
                    row.space_id,
                    &format!("video-{id}.mp4"),
                    "video/mp4",
                    Bytes::from(mp4),
                )
                .await?,
            ),
            None => None,
        }
    } else {
        None
    };
    let new_file = files::store(
        db,
        storage,
        row.household_id,
        row.created_by,
        row.space_id,
        &name,
        Some(e.mime),
        Bytes::from(e.bytes),
    )
    .await?;
    // A JPEG needs no JPEG preview; an H.264 video needs no H.264 copy.
    let drop_preview = row.kind != "video" && e.mime == "image/jpeg";
    let drop_copy = row.kind == "video" && c.video_codec == compress::VideoCodec::H264;
    let mut tx = db.begin().await?;
    sqlx::query(
        "UPDATE photos SET file_id = $2,
                original_sha256 = coalesce(original_sha256, $3),
                original_size = coalesce(original_size, $4),
                compression = $5,
                width = coalesce($6, width), height = coalesce($7, height),
                preview_file_id = CASE WHEN $8 THEN NULL ELSE preview_file_id END,
                video_file_id = CASE WHEN $9 THEN NULL ELSE coalesce($10, video_file_id) END
         WHERE id = $1",
    )
    .bind(id)
    .bind(new_file)
    .bind(&row.sha256)
    .bind(row.size_bytes)
    .bind(json!({ "format": e.ext, "saved": saved }))
    .bind(e.width.map(|w| w as i32))
    .bind(e.height.map(|h| h as i32))
    .bind(drop_preview)
    .bind(drop_copy)
    .bind(copy)
    .execute(&mut *tx)
    .await?;
    // A phone's record of the asset follows the photo to its new file.
    sqlx::query("UPDATE device_assets SET file_id = $2 WHERE file_id = $1")
        .bind(row.file_id)
        .bind(new_file)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    files::release(db, storage, row.file_id).await?;
    if drop_preview && let Some(p) = row.preview_file_id {
        files::release(db, storage, p).await?;
    }
    if drop_copy && let Some(v) = row.video_file_id {
        files::release(db, storage, v).await?;
    }
    crate::storage::place::relayout_item(db, row.household_id, "photos", id).await?;
    tracing::info!(photo = %id, saved, "photo compressed");
    Ok(Outcome::Saved(saved))
}

async fn encode(
    bytes: Bytes,
    kind: String,
    mime: String,
    filename: &str,
    c: &Compression,
) -> std::result::Result<Option<compress::Encoded>, String> {
    let ext = filename
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_else(|| "mp4".into());
    let c = c.clone();
    homy_jobs::blocking(move || {
        if kind == "video" {
            compress::video(&bytes, &ext, &c)
        } else {
            compress::image(&bytes, &mime, &c)
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

async fn mark(db: &PgPool, id: Uuid, how: serde_json::Value) -> Result<()> {
    sqlx::query("UPDATE photos SET compression = $2 WHERE id = $1")
        .bind(id)
        .bind(how)
        .execute(db)
        .await?;
    Ok(())
}

/// Start compressing the photos already in the library (once: a queued run isn't doubled).
pub async fn start_library(db: &PgPool, household_id: Uuid) -> Result<()> {
    if settings::get(db, household_id).await?.compression.mode != StorageMode::Compressed {
        return Err(Error::validation(
            "choose compressed storage in Photos settings first",
        ));
    }
    let queued: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM jobs WHERE kind = $1 AND household_id = $2
                          AND status IN ('queued', 'running'))",
    )
    .bind(LIBRARY_JOB)
    .bind(household_id)
    .fetch_one(db)
    .await?;
    if !queued {
        homy_jobs::enqueue(
            db,
            homy_jobs::NewJob::new(LIBRARY_JOB, json!({}))
                .household(household_id)
                .requested(),
        )
        .await?;
    }
    Ok(())
}

/// Compress the next photos of the library; the job goes on with the rest at its next turn. A
/// photo that fails is marked and skipped, so the library always moves on.
pub async fn library_batch(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
) -> Result<homy_jobs::Outcome> {
    if settings::get(db, household_id).await?.compression.mode != StorageMode::Compressed {
        return Ok(homy_jobs::Outcome::Done);
    }
    let job = homy_jobs::current();
    let left: i64 = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM photos p WHERE p.household_id = $1 AND {}",
        waiting_sql()
    ))
    .bind(household_id)
    .bind(video::available())
    .fetch_one(db)
    .await?;
    job.left(left);
    let ids: Vec<Uuid> = sqlx::query_scalar(&format!(
        "SELECT p.id FROM photos p WHERE p.household_id = $1 AND {}
         ORDER BY p.created_at LIMIT $3",
        waiting_sql()
    ))
    .bind(household_id)
    .bind(video::available())
    .bind(BATCH)
    .fetch_all(db)
    .await?;
    for &id in &ids {
        if job.should_stop() {
            return Ok(homy_jobs::Outcome::Again(json!({})));
        }
        if let Err(e) = compress(db, storage, id).await {
            tracing::warn!(photo = %id, "compression failed: {e}");
        }
        job.step(1);
    }
    Ok(if ids.len() as i64 == BATCH {
        homy_jobs::Outcome::Again(json!({}))
    } else {
        homy_jobs::Outcome::Done
    })
}

/// Where compression stands in the household.
#[derive(Debug, Serialize, ToSchema)]
pub struct CompressionStatus {
    pub encoders: Encoders,
    /// Photos and videos not compressed yet, and their size.
    pub waiting: i64,
    pub waiting_bytes: i64,
    /// Photos and videos stored compressed, and the bytes it saved.
    pub compressed: i64,
    pub saved_bytes: i64,
    /// A library run is queued or running.
    pub running: bool,
}

pub async fn status(db: &PgPool, household_id: Uuid) -> Result<CompressionStatus> {
    let (waiting, waiting_bytes, compressed, saved_bytes): (i64, i64, i64, i64) =
        sqlx::query_as(&format!(
            "SELECT count(*) FILTER (WHERE {w}),
                    coalesce(sum(f.size_bytes) FILTER (WHERE {w}), 0)::bigint,
                    count(*) FILTER (WHERE p.compression ? 'saved'),
                    coalesce(sum((p.compression->>'saved')::bigint), 0)::bigint
             FROM photos p JOIN files f ON f.id = p.file_id
             WHERE p.household_id = $1",
            w = waiting_sql()
        ))
        .bind(household_id)
        .bind(video::available())
        .fetch_one(db)
        .await?;
    let running: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM jobs WHERE kind = $1 AND household_id = $2
                          AND status IN ('queued', 'running'))",
    )
    .bind(LIBRARY_JOB)
    .bind(household_id)
    .fetch_one(db)
    .await?;
    Ok(CompressionStatus {
        encoders: compress::encoders(),
        waiting,
        waiting_bytes,
        compressed,
        saved_bytes,
        running,
    })
}

/// How much compressing the library would save, from a few photos (and the smallest video)
/// compressed in memory with the current settings.
#[derive(Debug, Serialize, ToSchema)]
pub struct CompressionEstimate {
    pub waiting: i64,
    pub waiting_bytes: i64,
    /// The library's estimated size once compressed.
    pub after_bytes: i64,
    /// How many files were measured.
    pub sampled: i64,
}

pub async fn estimate(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    c: &Compression,
) -> Result<CompressionEstimate> {
    let videos = video::available();
    let (photo_bytes, video_bytes, waiting): (i64, i64, i64) = sqlx::query_as(&format!(
        "SELECT coalesce(sum(f.size_bytes) FILTER (WHERE p.kind <> 'video'), 0)::bigint,
                coalesce(sum(f.size_bytes) FILTER (WHERE p.kind = 'video'), 0)::bigint,
                count(*)
         FROM photos p JOIN files f ON f.id = p.file_id
         WHERE p.household_id = $1 AND {}",
        waiting_sql()
    ))
    .bind(household_id)
    .bind(videos)
    .fetch_one(db)
    .await?;
    let mut sample: Vec<(Uuid, String, i64, String, String)> = sqlx::query_as(&format!(
        "SELECT f.id, p.kind, f.size_bytes, f.mime, f.filename
         FROM photos p JOIN files f ON f.id = p.file_id
         WHERE p.household_id = $1 AND {} AND p.kind <> 'video'
         ORDER BY random() LIMIT $3",
        waiting_sql()
    ))
    .bind(household_id)
    .bind(videos)
    .bind(SAMPLE_PHOTOS)
    .fetch_all(db)
    .await?;
    if videos {
        sample.extend(
            sqlx::query_as::<_, (Uuid, String, i64, String, String)>(&format!(
                "SELECT f.id, p.kind, f.size_bytes, f.mime, f.filename
                 FROM photos p JOIN files f ON f.id = p.file_id
                 WHERE p.household_id = $1 AND {} AND p.kind = 'video'
                 ORDER BY f.size_bytes LIMIT 1",
                waiting_sql()
            ))
            .bind(household_id)
            .bind(videos)
            .fetch_optional(db)
            .await?,
        );
    }
    // Ratios measured per kind; a kind not measured counts as not shrinking.
    let (mut photo_in, mut photo_out, mut video_in, mut video_out) = (0i64, 0i64, 0i64, 0i64);
    for (file, kind, size, mime, filename) in &sample {
        let bytes = files::content(db, storage, household_id, *file)
            .await?
            .bytes;
        let out = match encode(bytes, kind.clone(), mime.clone(), filename, c).await {
            Ok(Some(e)) => e.bytes.len() as i64,
            _ => *size,
        };
        if kind == "video" {
            video_in += size;
            video_out += out;
        } else {
            photo_in += size;
            photo_out += out;
        }
    }
    let scale = |total: i64, i: i64, o: i64| {
        if i > 0 {
            (total as f64 * o as f64 / i as f64) as i64
        } else {
            total
        }
    };
    Ok(CompressionEstimate {
        waiting,
        waiting_bytes: photo_bytes + video_bytes,
        after_bytes: scale(photo_bytes, photo_in, photo_out)
            + scale(video_bytes, video_in, video_out),
        sampled: sample.len() as i64,
    })
}
