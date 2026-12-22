//! Moving files to where they belong: the storage their route points to, under their readable
//! path. Each move copies, checks the copy's size, switches the database, then deletes the old
//! copy, so a file is readable throughout and an interrupted move just runs again.

use super::layout::{self, Placement};
use super::{Stores, locations, unreachable};
use crate::{Error, Result};
use bytes::Bytes;
use homy_storage::{Storage, StorageError};
use serde_json::json;
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;

/// Payload `{file_id}`: put the file where it belongs.
pub const PLACE_JOB: &str = "storage.place";
/// Payload `{location_id, key}`: delete a released file from a connected storage.
pub const DELETE_JOB: &str = "storage.delete";

/// A sleeping NAS can be away for days: keep retrying (backoff tops out at an hour).
const PLACE_ATTEMPTS: i32 = 200;
/// How long a file may wait for the item that uses it before it is filed under `Other/`.
const ORPHAN_GRACE_MINUTES: i64 = 10;

/// Whether the household has connected storages at all; nothing to place otherwise.
async fn has_locations(db: &PgPool, household_id: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM storage_locations WHERE household_id = $1)",
    )
    .bind(household_id)
    .fetch_one(db)
    .await?)
}

/// Queue a placement for each file after `delay`; one already waiting runs no later than that.
pub async fn queue(db: &PgPool, household_id: Uuid, files: &[Uuid], delay: Duration) -> Result<()> {
    if files.is_empty() || !has_locations(db, household_id).await? {
        return Ok(());
    }
    sqlx::query(
        "UPDATE jobs SET run_at = least(run_at, now() + make_interval(secs => $3))
         WHERE kind = $1 AND status = 'queued' AND payload->>'file_id' = ANY($2::text[])",
    )
    .bind(PLACE_JOB)
    .bind(files.iter().map(Uuid::to_string).collect::<Vec<_>>())
    .bind(delay.as_secs_f64())
    .execute(db)
    .await?;
    sqlx::query(
        "INSERT INTO jobs (id, household_id, kind, payload, max_attempts, run_at)
         SELECT gen_random_uuid(), $1, $2, jsonb_build_object('file_id', f), $4,
                now() + make_interval(secs => $5)
         FROM unnest($3::uuid[]) AS f
         WHERE NOT EXISTS (
             SELECT 1 FROM jobs j WHERE j.kind = $2 AND j.status = 'queued'
               AND j.payload->>'file_id' = f::text
         )",
    )
    .bind(household_id)
    .bind(PLACE_JOB)
    .bind(files)
    .bind(PLACE_ATTEMPTS)
    .bind(delay.as_secs_f64())
    .execute(db)
    .await?;
    Ok(())
}

/// After an item was renamed or moved: files on a storage move to their new path; files still
/// waiting to be placed go now. Files on the Homy server stay until the owner moves them.
async fn relayout(db: &PgPool, household_id: Uuid, files: Vec<Uuid>) -> Result<()> {
    if files.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "UPDATE jobs SET run_at = least(run_at, now())
         WHERE kind = $1 AND status = 'queued' AND payload->>'file_id' = ANY($2::text[])",
    )
    .bind(PLACE_JOB)
    .bind(files.iter().map(Uuid::to_string).collect::<Vec<_>>())
    .execute(db)
    .await?;
    let stored: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM files WHERE id = ANY($1) AND location_id IS NOT NULL")
            .bind(&files)
            .fetch_all(db)
            .await?;
    queue(db, household_id, &stored, Duration::ZERO).await
}

/// Queue every document file in the household (after a folder rename or move).
pub async fn relayout_documents(db: &PgPool, household_id: Uuid) -> Result<()> {
    if !has_locations(db, household_id).await? {
        return Ok(());
    }
    let files: Vec<Uuid> =
        sqlx::query_scalar("SELECT file_id FROM documents WHERE household_id = $1")
            .bind(household_id)
            .fetch_all(db)
            .await?;
    relayout(db, household_id, files).await
}

/// Queue the files behind an item (`photos`, `documents` or `inbox_items`) after it moved or
/// was renamed.
pub async fn relayout_item(db: &PgPool, household_id: Uuid, table: &str, id: Uuid) -> Result<()> {
    if !has_locations(db, household_id).await? {
        return Ok(());
    }
    let sql = match table {
        "photos" => {
            "SELECT f FROM photos p, unnest(ARRAY[p.file_id, p.thumb_file_id, p.preview_file_id]) f
             WHERE p.id = $1 AND p.household_id = $2 AND f IS NOT NULL"
        }
        "documents" => "SELECT file_id FROM documents WHERE id = $1 AND household_id = $2",
        "inbox_items" => "SELECT file_id FROM inbox_items WHERE id = $1 AND household_id = $2",
        _ => return Ok(()),
    };
    let files: Vec<Uuid> = sqlx::query_scalar(sql)
        .bind(id)
        .bind(household_id)
        .fetch_all(db)
        .await?;
    relayout(db, household_id, files).await
}

fn storage_error(name: &str, e: StorageError) -> Error {
    match e {
        StorageError::NotFound => Error::not_found("file"),
        StorageError::Other(_) => unreachable(name),
    }
}

async fn location_name(db: &PgPool, id: Uuid) -> String {
    sqlx::query_scalar("SELECT name FROM storage_locations WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| "storage".into())
}

/// Read a stored file wherever it is. An unreachable storage answers 503.
pub async fn read(
    db: &PgPool,
    stores: &Stores,
    location: Option<Uuid>,
    key: &str,
) -> Result<Bytes> {
    let Some(id) = location else {
        return stores.server().get(key).await.map_err(|e| match e {
            StorageError::NotFound => Error::not_found("file"),
            e => Error::internal(e),
        });
    };
    let storage = stores.location(db, id).await?;
    match storage.get(key).await {
        Ok(b) => Ok(b),
        Err(e) => {
            let name = location_name(db, id).await;
            if let StorageError::Other(msg) = &e {
                locations::mark_unreachable(db, id, msg).await;
            }
            Err(storage_error(&name, e))
        }
    }
}

#[derive(sqlx::FromRow)]
struct FileRow {
    household_id: Uuid,
    location_id: Option<Uuid>,
    storage_key: String,
    sha256: String,
    filename: String,
    size_bytes: i64,
    /// Created within the grace period.
    young: bool,
}

async fn file_row(db: &PgPool, id: Uuid) -> Result<Option<FileRow>> {
    Ok(sqlx::query_as(
        "SELECT household_id, location_id, storage_key, sha256, filename, size_bytes,
                created_at > now() - make_interval(mins => $2) AS young
         FROM files WHERE id = $1",
    )
    .bind(id)
    .bind(ORPHAN_GRACE_MINUTES as i32)
    .fetch_optional(db)
    .await?)
}

/// The server key of content: shared by every file of the household with the same bytes.
fn server_key(household_id: Uuid, sha: &str) -> String {
    format!("households/{household_id}/{sha}")
}

/// Holds a per-file advisory lock on its own connection until dropped.
struct FileLock(Option<sqlx::pool::PoolConnection<sqlx::Postgres>>, i64);

impl FileLock {
    async fn take(db: &PgPool, file: Uuid) -> Result<Option<Self>> {
        let key = i64::from_be_bytes(file.as_bytes()[8..].try_into().expect("8 bytes"));
        let mut conn = db.acquire().await?;
        let got: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock($1)")
            .bind(key)
            .fetch_one(&mut *conn)
            .await?;
        Ok(got.then_some(Self(Some(conn), key)))
    }

    async fn release(mut self) {
        if let Some(mut conn) = self.0.take() {
            let _ = sqlx::query("SELECT pg_advisory_unlock($1)")
                .bind(self.1)
                .execute(&mut *conn)
                .await;
        }
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        // A connection dropped while still locked is closed, which frees the lock.
        if let Some(conn) = self.0.take() {
            drop(conn.detach());
        }
    }
}

/// Move one file to where it belongs, if it isn't there yet.
pub async fn place(db: &PgPool, stores: &Stores, file_id: Uuid) -> Result<()> {
    let Some(lock) = FileLock::take(db, file_id).await? else {
        return Err(Error::Conflict("the file is being moved already".into()));
    };
    let result = place_locked(db, stores, file_id).await;
    lock.release().await;
    result
}

async fn place_locked(db: &PgPool, stores: &Stores, file_id: Uuid) -> Result<()> {
    let Some(f) = file_row(db, file_id).await? else {
        return Ok(()); // deleted meanwhile
    };
    let placement = match layout::placement(db, file_id, f.young).await? {
        Some(p) => p,
        // The item that uses it may not be saved, or processed, yet.
        None if f.young => return Err(Error::Conflict("the file isn't ready to move yet".into())),
        None => layout::other(&f.filename),
    };
    let dest = locations::destination(db, f.household_id, placement.target).await?;
    match dest {
        None => to_server(db, stores, &f, file_id).await,
        Some(l) => to_location(db, stores, &f, file_id, l, &placement).await,
    }
}

async fn copy(db: &PgPool, stores: &Stores, f: &FileRow, to: &Storage, key: &str) -> Result<()> {
    let bytes = read(db, stores, f.location_id, &f.storage_key).await?;
    to.put(key, bytes).await.map_err(Error::internal)?;
    let size = to
        .stat(key)
        .await
        .map_err(Error::internal)?
        .map(|m| m.size as i64);
    if size != Some(f.size_bytes) {
        return Err(Error::internal(format!(
            "copy of {key} has {size:?} bytes, expected {}",
            f.size_bytes
        )));
    }
    Ok(())
}

/// Delete the copy a file had before it moved: on the server only when no other file of the
/// household uses the same bytes.
async fn drop_old(db: &PgPool, stores: &Stores, location: Option<Uuid>, key: &str) -> Result<()> {
    match location {
        None => {
            let (others,): (i64,) = sqlx::query_as(
                "SELECT count(*) FROM files WHERE location_id IS NULL AND storage_key = $1",
            )
            .bind(key)
            .fetch_one(db)
            .await?;
            if others == 0
                && let Err(e) = stores.server().delete(key).await
            {
                tracing::warn!("could not delete {key}: {e}");
            }
            Ok(())
        }
        Some(l) => queue_delete(db, l, key).await,
    }
}

async fn to_server(db: &PgPool, stores: &Stores, f: &FileRow, file_id: Uuid) -> Result<()> {
    let Some(from) = f.location_id else {
        return Ok(()); // already there
    };
    let key = server_key(f.household_id, &f.sha256);
    let present: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM files WHERE location_id IS NULL AND storage_key = $1)",
    )
    .bind(&key)
    .fetch_one(db)
    .await?;
    if !present {
        copy(db, stores, f, stores.server(), &key).await?;
    }
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE files SET location_id = NULL, storage_key = $2 WHERE id = $1")
        .bind(file_id)
        .bind(&key)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM storage_paths WHERE file_id = $1")
        .bind(file_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    drop_old(db, stores, Some(from), &f.storage_key).await
}

/// Claim a free path for the file on the location: `wanted`, else `wanted (2)` and so on.
/// Paths that exist on the storage without being Homy's are skipped, never overwritten.
async fn claim(
    db: &PgPool,
    storage: &Storage,
    location: Uuid,
    file_id: Uuid,
    wanted: &str,
) -> Result<String> {
    let release = |key: String| async move {
        sqlx::query(
            "DELETE FROM storage_paths WHERE location_id = $1 AND path_key = $2 AND file_id = $3",
        )
        .bind(location)
        .bind(key)
        .bind(file_id)
        .execute(db)
        .await
    };
    for n in 1..1000 {
        let path = layout::with_suffix(wanted, n);
        let key = layout::path_key(&path);
        // `inserted` is false when the claim already existed: ours from an earlier attempt, or
        // another file's.
        let (owner, inserted): (Uuid, bool) = sqlx::query_as(
            "INSERT INTO storage_paths (location_id, path_key, file_id) VALUES ($1, $2, $3)
             ON CONFLICT (location_id, path_key) DO UPDATE SET file_id = storage_paths.file_id
             RETURNING file_id, (xmax = 0)",
        )
        .bind(location)
        .bind(&key)
        .bind(file_id)
        .fetch_one(db)
        .await?;
        if owner != file_id {
            continue;
        }
        if !inserted {
            return Ok(path); // an earlier attempt claimed it and may have written part of it
        }
        match storage.stat(&path).await {
            Ok(None) => return Ok(path),
            // Someone else's file is there: never overwrite it.
            Ok(Some(_)) => {
                release(key).await?;
            }
            Err(e) => {
                release(key).await?;
                return Err(Error::internal(e));
            }
        }
    }
    Err(Error::Conflict(format!("no free name for {wanted}")))
}

async fn to_location(
    db: &PgPool,
    stores: &Stores,
    f: &FileRow,
    file_id: Uuid,
    dest: Uuid,
    placement: &Placement,
) -> Result<()> {
    if f.location_id == Some(dest) && layout::same_place(&f.storage_key, &placement.path) {
        return Ok(());
    }
    let storage = stores.location(db, dest).await?;
    let path = claim(db, &storage, dest, file_id, &placement.path).await?;
    let moved = if f.location_id == Some(dest) {
        rename(&storage, f, &path).await
    } else {
        copy(db, stores, f, &storage, &path).await
    };
    if let Err(e) = moved {
        sqlx::query("DELETE FROM storage_paths WHERE location_id = $1 AND path_key = $2")
            .bind(dest)
            .bind(layout::path_key(&path))
            .execute(db)
            .await?;
        if let Error::Internal(msg) = &e {
            locations::mark_unreachable(db, dest, msg).await;
        }
        return Err(e);
    }
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE files SET location_id = $2, storage_key = $3 WHERE id = $1")
        .bind(file_id)
        .bind(dest)
        .bind(&path)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "DELETE FROM storage_paths WHERE file_id = $1 AND NOT (location_id = $2 AND path_key = $3)",
    )
    .bind(file_id)
    .bind(dest)
    .bind(layout::path_key(&path))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    if f.location_id == Some(dest) {
        return Ok(()); // renamed in place
    }
    drop_old(db, stores, f.location_id, &f.storage_key).await
}

/// Rename a file within its storage, checking the result.
async fn rename(storage: &Storage, f: &FileRow, to: &str) -> Result<()> {
    match storage.rename(&f.storage_key, to).await {
        // An earlier attempt renamed it but didn't get to record it.
        Ok(()) | Err(StorageError::NotFound) => {}
        Err(e) => return Err(Error::internal(e)),
    }
    match storage.stat(to).await.map_err(Error::internal)? {
        Some(m) if m.size as i64 == f.size_bytes => Ok(()),
        other => Err(Error::internal(format!(
            "renamed {to} has {:?} bytes, expected {}",
            other.map(|m| m.size),
            f.size_bytes
        ))),
    }
}

/// Queue the deletion of a file from a connected storage.
pub(crate) async fn queue_delete(db: &PgPool, location: Uuid, key: &str) -> Result<()> {
    let household: Option<Uuid> =
        sqlx::query_scalar("SELECT household_id FROM storage_locations WHERE id = $1")
            .bind(location)
            .fetch_optional(db)
            .await?;
    let Some(household) = household else {
        return Ok(());
    };
    homy_jobs::enqueue(
        db,
        homy_jobs::NewJob::new(DELETE_JOB, json!({ "location_id": location, "key": key }))
            .household(household)
            .max_attempts(PLACE_ATTEMPTS),
    )
    .await?;
    Ok(())
}

/// Delete a file from a connected storage, unless a file row uses the path again.
pub async fn delete(db: &PgPool, stores: &Stores, location: Uuid, key: &str) -> Result<()> {
    let used: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM files WHERE location_id = $1 AND storage_key = $2)",
    )
    .bind(location)
    .bind(key)
    .fetch_one(db)
    .await?;
    if used {
        return Ok(());
    }
    let storage = match stores.location(db, location).await {
        Ok(s) => s,
        Err(Error::NotFound(_)) => return Ok(()), // the storage is gone
        Err(e) => return Err(e),
    };
    storage.delete(key).await.map_err(Error::internal)?;
    sqlx::query(
        "DELETE FROM storage_paths WHERE location_id = $1 AND path_key = $2
           AND NOT EXISTS (SELECT 1 FROM files f WHERE f.id = storage_paths.file_id AND f.location_id = $1)",
    )
    .bind(location)
    .bind(layout::path_key(key))
    .execute(db)
    .await?;
    Ok(())
}
