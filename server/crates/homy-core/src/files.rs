//! Stored files shared by documents and the inbox (content-addressed blobs).

use crate::error::{Error, Result};
use crate::new_id;
use crate::storage::{Stores, place};
use bytes::Bytes;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

pub struct FileContent {
    pub bytes: Bytes,
    pub mime: String,
    pub filename: String,
}

/// The last path segment, trimmed; `file` when empty.
pub fn clean_filename(name: &str) -> String {
    let f = name.rsplit(['/', '\\']).next().unwrap_or("").trim();
    if f.is_empty() {
        "file".into()
    } else {
        f.into()
    }
}

/// The MIME type to store, guessing from the extension when the client sent none.
pub fn guess_mime(filename: &str, given: Option<&str>) -> String {
    if let Some(m) = given
        .map(str::trim)
        // Browsers take a TypeScript file for an MPEG transport stream.
        .filter(|m| !m.is_empty() && *m != "application/octet-stream" && *m != "video/mp2t")
    {
        return m.to_ascii_lowercase();
    }
    let ext = filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => "application/pdf",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "mp4" => "video/mp4",
        "mov" | "qt" => "video/quicktime",
        "m4v" => "video/x-m4v",
        "webm" => "video/webm",
        "3gp" => "video/3gpp",
        "txt" | "log" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "js" | "mjs" | "cjs" | "jsx" => "text/javascript",
        "ts" | "tsx" | "vue" | "php" | "py" | "rs" | "sh" | "sql" | "yaml" | "yml" | "toml"
        | "ini" => "text/plain",
        "xml" => "application/xml",
        "svg" => "image/svg+xml",
        "tsv" => "text/tab-separated-values",
        "csv" => "text/csv",
        "json" => "application/json",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        _ => "application/octet-stream",
    }
    .into()
}

/// Bytes as a short size for messages: 1.5 GB.
pub fn human_size(bytes: i64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 || v >= 10.0 {
        format!("{v:.0} {}", units[i])
    } else {
        format!("{v:.1} {}", units[i])
    }
}

/// SQL true for files counted against quota bucket `$n` (a member, or NULL for the Family): the
/// Family space's files, or a member's personal files and what they uploaded to shared spaces.
fn in_bucket(n: usize) -> String {
    format!(
        "(CASE space_kind(space_id)
              WHEN 'family' THEN ${n}::uuid IS NULL
              WHEN 'personal' THEN (SELECT owner_user_id FROM spaces WHERE id = space_id) = ${n}::uuid
              ELSE created_by = ${n}::uuid END)"
    )
}

/// Bytes counted against a quota bucket (a member, or `None` for the Family space), each blob
/// counted once. See [`crate::spaces::quota_bucket`].
pub async fn space_used(db: &PgPool, household_id: Uuid, owner: Option<Uuid>) -> Result<i64> {
    Ok(sqlx::query_scalar(&format!(
        "SELECT COALESCE(SUM(size_bytes), 0)::BIGINT FROM (
             SELECT DISTINCT ON (storage_key) size_bytes FROM files
             WHERE household_id = $1 AND {}
         ) f",
        in_bucket(2)
    ))
    .bind(household_id)
    .bind(owner)
    .fetch_one(db)
    .await?)
}

/// The quota of a space: the member's own, else the household default; the Family quota for
/// `None`. `None` means no limit.
pub async fn space_quota(
    db: &PgPool,
    household_id: Uuid,
    owner: Option<Uuid>,
) -> Result<Option<i64>> {
    let q = crate::members::quotas(db, household_id).await?;
    Ok(match owner {
        None => q.shared_quota_bytes,
        Some(u) => crate::members::policy_of(db, household_id, u)
            .await?
            .storage_quota_bytes
            .or(q.default_quota_bytes),
    })
}

/// Refuse a new blob of `size` bytes that would take a space over its quota. Content already in
/// the space is not counted twice.
async fn check_quota(
    db: &PgPool,
    household_id: Uuid,
    owner: Option<Uuid>,
    key: &str,
    size: i64,
) -> Result<()> {
    let Some(limit) = space_quota(db, household_id, owner).await? else {
        return Ok(());
    };
    let already: Option<(Uuid,)> = sqlx::query_as(&format!(
        "SELECT id FROM files WHERE household_id = $1 AND storage_key = $2
           AND {} LIMIT 1",
        in_bucket(3)
    ))
    .bind(household_id)
    .bind(key)
    .bind(owner)
    .fetch_optional(db)
    .await?;
    if already.is_some() {
        return Ok(());
    }
    let used = space_used(db, household_id, owner).await?;
    if used + size > limit {
        let what = if owner.is_some() {
            "Your storage"
        } else {
            "The Family space"
        };
        return Err(Error::Conflict(format!(
            "{what} is full: {} of {} used. The household owner can raise the limit.",
            human_size(used),
            human_size(limit)
        )));
    }
    Ok(())
}

/// Store the bytes (once per household) and insert a `files` row in `space`, within the quota
/// it counts against. Returns the file id.
#[allow(clippy::too_many_arguments)]
pub async fn store(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Option<Uuid>,
    space: Uuid,
    filename: &str,
    mime: Option<&str>,
    bytes: Bytes,
) -> Result<Uuid> {
    put(
        db,
        storage,
        household_id,
        user_id,
        space,
        filename,
        mime,
        bytes,
        true,
    )
    .await
}

/// Store a file made from another one (a thumbnail) in `space`, outside the quota.
pub async fn store_derived(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    space: Uuid,
    filename: &str,
    mime: &str,
    bytes: Bytes,
) -> Result<Uuid> {
    put(
        db,
        storage,
        household_id,
        None,
        space,
        filename,
        Some(mime),
        bytes,
        false,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn put(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Option<Uuid>,
    space: Uuid,
    filename: &str,
    mime: Option<&str>,
    bytes: Bytes,
    quota: bool,
) -> Result<Uuid> {
    let owner = crate::spaces::quota_bucket(db, space, user_id).await?;
    let private = crate::spaces::kind_of(db, space).await?.0 != "family";
    if bytes.is_empty() {
        return Err(Error::validation("file is empty"));
    }
    let filename = clean_filename(filename);
    let mime = guess_mime(&filename, mime);
    let sha = format!("{:x}", Sha256::digest(&bytes));
    // A private file in a household that encrypts private spaces is never stored in the clear.
    let identity = crate::storage::crypt::wanted(db, storage, household_id, None, private).await?;
    let key = place::server_key(household_id, &sha, identity);
    if quota {
        check_quota(db, household_id, owner, &key, bytes.len() as i64).await?;
    }
    let exists: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM files
         WHERE household_id = $1 AND storage_key = $2 AND location_id IS NULL LIMIT 1",
    )
    .bind(household_id)
    .bind(&key)
    .fetch_optional(db)
    .await?;
    if exists.is_none() {
        let data = match identity {
            Some(i) => crate::storage::crypt::encrypt(db, i, &bytes).await?,
            None => bytes.clone(),
        };
        storage
            .server()
            .put(&key, data)
            .await
            .map_err(Error::internal)?;
    }
    let id = new_id();
    sqlx::query(
        "INSERT INTO files (id, household_id, storage_key, sha256, filename, mime, size_bytes,
                            created_by, space_id, identity_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(id)
    .bind(household_id)
    .bind(&key)
    .bind(&sha)
    .bind(&filename)
    .bind(&mime)
    .bind(bytes.len() as i64)
    .bind(user_id)
    .bind(space)
    .bind(identity)
    .execute(db)
    .await?;
    // Written to the Homy server first; then moved to the storage its route points to.
    place::queue(db, household_id, &[id], std::time::Duration::from_secs(5)).await?;
    Ok(id)
}

/// Read a file of this household.
pub async fn content(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    file_id: Uuid,
) -> Result<FileContent> {
    #[derive(sqlx::FromRow)]
    struct Row {
        location_id: Option<Uuid>,
        storage_key: String,
        identity_id: Option<Uuid>,
        mime: String,
        filename: String,
    }
    let row: Row = sqlx::query_as(
        "SELECT location_id, storage_key, identity_id, mime, filename FROM files
         WHERE id = $1 AND household_id = $2",
    )
    .bind(file_id)
    .bind(household_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("file"))?;
    let bytes = place::read(
        db,
        storage,
        row.location_id,
        &row.storage_key,
        row.identity_id,
    )
    .await?;
    Ok(FileContent {
        bytes,
        mime: row.mime,
        filename: row.filename,
    })
}

/// Part of a file of this household: the bytes, the file's full size and its type.
pub struct FileRange {
    pub bytes: Bytes,
    pub start: u64,
    pub total: u64,
    pub mime: String,
}

/// Read `start..=end` of a file (to its end when `end` is unset, capped at `max` bytes).
pub async fn content_range(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    file_id: Uuid,
    start: u64,
    end: Option<u64>,
    max: u64,
) -> Result<FileRange> {
    let row: (Option<Uuid>, String, Option<Uuid>, String, i64) = sqlx::query_as(
        "SELECT location_id, storage_key, identity_id, mime, size_bytes FROM files
         WHERE id = $1 AND household_id = $2",
    )
    .bind(file_id)
    .bind(household_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("file"))?;
    let (location, key, identity, mime, size) = row;
    let total = size.max(0) as u64;
    if start >= total {
        return Err(Error::RangeNotSatisfiable(total));
    }
    let last = end.unwrap_or(total - 1).min(total - 1).min(start + max - 1);
    if last < start {
        return Err(Error::RangeNotSatisfiable(total));
    }
    let bytes = place::read_range(db, storage, location, &key, identity, start..last + 1).await?;
    Ok(FileRange {
        bytes,
        start,
        total,
        mime,
    })
}

/// Delete a `files` row nothing references any more, and its stored copy: on the Homy server
/// when no other row uses the same bytes, on a connected storage through a job.
///
/// Its earlier versions go with it; one of them alone stays while the file it is a version of does.
pub async fn release(db: &PgPool, storage: &Stores, file_id: Uuid) -> Result<()> {
    let versions = crate::files_edit::version_files(db, file_id).await?;
    if release_one(db, storage, file_id).await? {
        // Their rows went with the file, so nothing holds them any more.
        for v in versions {
            release_one(db, storage, v).await?;
        }
    }
    Ok(())
}

/// Whether the row was deleted (nothing referenced it).
async fn release_one(db: &PgPool, storage: &Stores, file_id: Uuid) -> Result<bool> {
    let key: Option<(String, Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "DELETE FROM files f WHERE f.id = $1
           AND NOT EXISTS (SELECT 1 FROM documents d WHERE d.file_id = f.id)
           AND NOT EXISTS (SELECT 1 FROM inbox_items i WHERE i.file_id = f.id)
           AND NOT EXISTS (SELECT 1 FROM todo_attachments t WHERE t.file_id = f.id)
           AND NOT EXISTS (SELECT 1 FROM drive_files df WHERE df.file_id = f.id)
           AND NOT EXISTS (SELECT 1 FROM file_versions v WHERE v.file_id = f.id)
           AND NOT EXISTS (SELECT 1 FROM share_uploads u
                           WHERE f.id IN (u.file_id, u.thumb_file_id))
           AND NOT EXISTS (SELECT 1 FROM photos p
                           WHERE f.id IN (p.file_id, p.thumb_file_id, p.preview_file_id,
                                          p.motion_file_id, p.video_file_id))
         RETURNING f.storage_key, f.location_id, f.import_id",
    )
    .bind(file_id)
    .fetch_optional(db)
    .await?;
    let deleted = key.is_some();
    if let Some((key, Some(location), Some(import))) = &key {
        // An imported file: stays on its storage unless the import says otherwise, and a rescan
        // must not bring it back.
        crate::storage::import::forget_file(db, *import, *location, key).await?;
        return Ok(deleted);
    }
    let key = key.map(|(k, l, _)| (k, l));
    if let Some((key, Some(location))) = &key {
        place::queue_delete(db, *location, key).await?;
        return Ok(deleted);
    }
    if let Some((key, None)) = key {
        let (others,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM files WHERE storage_key = $1 AND location_id IS NULL",
        )
        .bind(&key)
        .fetch_one(db)
        .await?;
        if others == 0
            && let Err(e) = storage.server().delete(&key).await
        {
            tracing::warn!("could not delete blob {key}: {e}");
        }
    }
    Ok(deleted)
}
