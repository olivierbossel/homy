//! Resumable uploads. A phone sends a large photo or video in chunks, each at the offset the server
//! has reached, so a dropped connection resumes where it stopped. The bytes wait in
//! `HOMY_DATA_DIR/uploads/<id>` until the upload is taken (its SHA-256 checked) or it expires.

use crate::storage::Stores;
use crate::{Error, Result, files, new_id};
use bytes::Bytes;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool};
use std::path::PathBuf;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use utoipa::ToSchema;
use uuid::Uuid;

/// How long an unfinished upload is kept.
pub const UPLOAD_HOURS: i64 = 24;
/// The largest chunk one request may carry.
pub const MAX_CHUNK: usize = 16 * 1024 * 1024;

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewUpload {
    pub filename: String,
    pub mime: Option<String>,
    /// The whole file's size in bytes.
    pub size: i64,
    /// The whole file's SHA-256, in lowercase hex.
    pub sha256: String,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Upload {
    pub id: Uuid,
    pub filename: String,
    pub mime: Option<String>,
    pub size: i64,
    pub sha256: String,
    /// The bytes received so far: the offset of the next chunk.
    pub offset: i64,
    pub expires_at: DateTime<Utc>,
}

/// A complete upload, read back and checked.
pub struct Received {
    pub filename: String,
    pub mime: Option<String>,
    pub sha256: String,
    pub bytes: Bytes,
}

const SELECT: &str = "SELECT id, filename, mime, size_bytes AS size, sha256, received AS offset, \
     expires_at FROM uploads";

fn path(storage: &Stores, id: Uuid) -> PathBuf {
    storage.data_dir().join("uploads").join(id.to_string())
}

pub fn check_sha256(sha: &str) -> Result<String> {
    let sha = sha.trim().to_ascii_lowercase();
    if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::validation("sha256 must be 64 hex characters"));
    }
    Ok(sha)
}

/// Open an upload of `size` bytes; `max` is the largest file this kind of upload may be.
pub async fn create(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Uuid,
    input: NewUpload,
    max: u64,
) -> Result<Upload> {
    let filename = files::clean_filename(&input.filename);
    let sha = check_sha256(&input.sha256)?;
    if input.size <= 0 {
        return Err(Error::validation("the file is empty"));
    }
    if input.size as u64 > max {
        return Err(Error::validation(format!(
            "file is larger than {} MB",
            max / 1024 / 1024
        )));
    }
    let id = new_id();
    let dir = storage.data_dir().join("uploads");
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(Error::internal)?;
    tokio::fs::File::create(path(storage, id))
        .await
        .map_err(Error::internal)?;
    sqlx::query(
        "INSERT INTO uploads (id, household_id, user_id, filename, mime, size_bytes, sha256,
                              expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(household_id)
    .bind(user_id)
    .bind(&filename)
    .bind(
        input
            .mime
            .as_deref()
            .map(str::trim)
            .filter(|m| !m.is_empty()),
    )
    .bind(input.size)
    .bind(&sha)
    .bind(Utc::now() + Duration::hours(UPLOAD_HOURS))
    .execute(db)
    .await?;
    get(db, household_id, user_id, id).await
}

/// An upload of this member that hasn't expired.
pub async fn get(db: &PgPool, household_id: Uuid, user_id: Uuid, id: Uuid) -> Result<Upload> {
    sqlx::query_as::<_, Upload>(&format!(
        "{SELECT} WHERE id = $1 AND household_id = $2 AND user_id = $3 AND expires_at > now()"
    ))
    .bind(id)
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("upload"))
}

/// Add a chunk at `offset`, which must be where the upload stands. A chunk sent again after a
/// lost answer (its end already received) is accepted without writing it twice.
pub async fn append(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Uuid,
    id: Uuid,
    offset: i64,
    chunk: Bytes,
) -> Result<Upload> {
    if chunk.len() > MAX_CHUNK {
        return Err(Error::validation(format!(
            "a chunk is at most {} MB",
            MAX_CHUNK / 1024 / 1024
        )));
    }
    let mut tx = db.begin().await?;
    let (received, size): (i64, i64) = sqlx::query_as(
        "SELECT received, size_bytes FROM uploads
         WHERE id = $1 AND household_id = $2 AND user_id = $3 AND expires_at > now()
         FOR UPDATE",
    )
    .bind(id)
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| Error::not_found("upload"))?;
    let end = offset + chunk.len() as i64;
    if offset < received && end <= received {
        tx.commit().await?;
        return get(db, household_id, user_id, id).await;
    }
    if offset != received {
        return Err(Error::Conflict(format!(
            "the upload is at offset {received}, not {offset}"
        )));
    }
    if end > size {
        return Err(Error::validation("the chunk goes past the file's size"));
    }
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .open(path(storage, id))
        .await
        .map_err(Error::internal)?;
    // Drop what a request cut short may have left after the last recorded offset.
    file.set_len(received as u64)
        .await
        .map_err(Error::internal)?;
    file.seek(std::io::SeekFrom::Start(received as u64))
        .await
        .map_err(Error::internal)?;
    file.write_all(&chunk).await.map_err(Error::internal)?;
    file.flush().await.map_err(Error::internal)?;
    file.sync_data().await.map_err(Error::internal)?;
    sqlx::query("UPDATE uploads SET received = $2 WHERE id = $1")
        .bind(id)
        .bind(end)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    get(db, household_id, user_id, id).await
}

/// Add the rest of the file in one streamed request, starting at `offset`: what iOS sends from a
/// background session, which can't split a file into chunks. The bytes are written as they come,
/// with the progress recorded every [`MAX_CHUNK`], so a cut request resumes where it stopped.
/// Bytes before the upload's offset (a background upload started again from its beginning) are
/// skipped, not written twice.
pub async fn append_stream<S, E>(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Uuid,
    id: Uuid,
    offset: i64,
    mut body: S,
) -> Result<Upload>
where
    S: futures::Stream<Item = std::result::Result<Bytes, E>> + Unpin,
    E: std::fmt::Display,
{
    use futures::StreamExt;
    let up = get(db, household_id, user_id, id).await?;
    let mut received = up.offset;
    if offset > received {
        return Err(Error::Conflict(format!(
            "the upload is at offset {received}, not {offset}"
        )));
    }
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .open(path(storage, id))
        .await
        .map_err(Error::internal)?;
    file.set_len(received as u64)
        .await
        .map_err(Error::internal)?;
    file.seek(std::io::SeekFrom::Start(received as u64))
        .await
        .map_err(Error::internal)?;
    // Where the next byte of the request goes in the file.
    let mut at = offset;
    let mut unsaved = 0usize;
    let mut failure = None;
    while let Some(part) = body.next().await {
        let part = match part {
            Ok(p) => p,
            Err(e) => {
                failure = Some(Error::validation(format!("the upload was cut: {e}")));
                break;
            }
        };
        let mut data = &part[..];
        if at < received {
            let skip = ((received - at) as usize).min(data.len());
            data = &data[skip..];
            at += skip as i64;
        }
        if data.is_empty() {
            continue;
        }
        if at + data.len() as i64 > up.size {
            failure = Some(Error::validation("the upload goes past the file's size"));
            break;
        }
        if let Err(e) = file.write_all(data).await {
            failure = Some(Error::internal(e));
            break;
        }
        at += data.len() as i64;
        received = at;
        unsaved += data.len();
        if unsaved >= MAX_CHUNK {
            save_progress(db, &mut file, id, received).await?;
            unsaved = 0;
        }
    }
    save_progress(db, &mut file, id, received).await?;
    match failure {
        Some(e) => Err(e),
        None => get(db, household_id, user_id, id).await,
    }
}

/// Make the bytes written so far durable and record them.
async fn save_progress(
    db: &PgPool,
    file: &mut tokio::fs::File,
    id: Uuid,
    received: i64,
) -> Result<()> {
    file.flush().await.map_err(Error::internal)?;
    file.sync_data().await.map_err(Error::internal)?;
    sqlx::query("UPDATE uploads SET received = $2 WHERE id = $1 AND received <= $2")
        .bind(id)
        .bind(received)
        .execute(db)
        .await?;
    Ok(())
}

/// Take a complete upload: check its size and SHA-256 and hand back its bytes. The upload is
/// gone afterwards, also when the check fails (the phone then starts over).
pub async fn take(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Uuid,
    id: Uuid,
) -> Result<Received> {
    let up = get(db, household_id, user_id, id).await?;
    if up.offset < up.size {
        return Err(Error::Conflict(format!(
            "the upload has {} of {} bytes",
            up.offset, up.size
        )));
    }
    let bytes = tokio::fs::read(path(storage, id))
        .await
        .map_err(Error::internal)?;
    remove(db, storage, id).await?;
    let sha = format!("{:x}", Sha256::digest(&bytes));
    if bytes.len() as i64 != up.size || sha != up.sha256 {
        return Err(Error::validation(
            "the file received doesn't match its SHA-256: send it again",
        ));
    }
    Ok(Received {
        filename: up.filename,
        mime: up.mime,
        sha256: sha,
        bytes: Bytes::from(bytes),
    })
}

/// Take a complete upload as a file: check its size and SHA-256 while reading it, move it to
/// `dest` and return its name. For large uploads (archives) that shouldn't be held in memory.
pub async fn take_file(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Uuid,
    id: Uuid,
    dest: &std::path::Path,
) -> Result<String> {
    use tokio::io::AsyncReadExt;
    let up = get(db, household_id, user_id, id).await?;
    if up.offset < up.size {
        return Err(Error::Conflict(format!(
            "the upload has {} of {} bytes",
            up.offset, up.size
        )));
    }
    let src = path(storage, id);
    let mut file = tokio::fs::File::open(&src).await.map_err(Error::internal)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut size = 0i64;
    loop {
        let n = file.read(&mut buf).await.map_err(Error::internal)?;
        if n == 0 {
            break;
        }
        size += n as i64;
        hasher.update(&buf[..n]);
    }
    drop(file);
    let sha = format!("{:x}", hasher.finalize());
    if size != up.size || sha != up.sha256 {
        remove(db, storage, id).await?;
        return Err(Error::validation(
            "the file received doesn't match its SHA-256: send it again",
        ));
    }
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(Error::internal)?;
    }
    tokio::fs::rename(&src, dest)
        .await
        .map_err(Error::internal)?;
    remove(db, storage, id).await?;
    Ok(up.filename)
}

/// Cancel an upload of this member.
pub async fn cancel(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Uuid,
    id: Uuid,
) -> Result<()> {
    get(db, household_id, user_id, id).await?;
    remove(db, storage, id).await
}

async fn remove(db: &PgPool, storage: &Stores, id: Uuid) -> Result<()> {
    sqlx::query("DELETE FROM uploads WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    match tokio::fs::remove_file(path(storage, id)).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::internal(e)),
        _ => Ok(()),
    }
}

/// Throw away expired uploads; returns how many.
pub async fn purge_expired(db: &PgPool, storage: &Stores) -> Result<usize> {
    let ids: Vec<(Uuid,)> = sqlx::query_as("SELECT id FROM uploads WHERE expires_at <= now()")
        .fetch_all(db)
        .await?;
    for (id,) in &ids {
        remove(db, storage, *id).await?;
    }
    Ok(ids.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_is_checked() {
        let ok = "AB".repeat(32);
        assert_eq!(check_sha256(&ok).unwrap(), "ab".repeat(32));
        assert!(check_sha256("abc").is_err());
        assert!(check_sha256(&"zz".repeat(32)).is_err());
    }
}
