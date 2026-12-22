//! Stored files shared by documents and the inbox (content-addressed blobs).

use crate::error::{Error, Result};
use crate::new_id;
use bytes::Bytes;
use homy_storage::Storage;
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
        .filter(|m| !m.is_empty() && *m != "application/octet-stream")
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
        "txt" | "md" => "text/plain",
        "csv" => "text/csv",
        "json" => "application/json",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        _ => "application/octet-stream",
    }
    .into()
}

/// Store the bytes (once per household) and insert a `files` row. Returns the file id.
pub async fn store(
    db: &PgPool,
    storage: &Storage,
    household_id: Uuid,
    user_id: Option<Uuid>,
    filename: &str,
    mime: Option<&str>,
    bytes: Bytes,
) -> Result<Uuid> {
    if bytes.is_empty() {
        return Err(Error::validation("file is empty"));
    }
    let filename = clean_filename(filename);
    let mime = guess_mime(&filename, mime);
    let sha = format!("{:x}", Sha256::digest(&bytes));
    let key = format!("households/{household_id}/{sha}");
    let exists: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM files WHERE household_id = $1 AND storage_key = $2 LIMIT 1")
            .bind(household_id)
            .bind(&key)
            .fetch_optional(db)
            .await?;
    if exists.is_none() {
        storage
            .put(&key, bytes.clone())
            .await
            .map_err(Error::internal)?;
    }
    let id = new_id();
    sqlx::query(
        "INSERT INTO files (id, household_id, storage_key, sha256, filename, mime, size_bytes, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(household_id)
    .bind(&key)
    .bind(&sha)
    .bind(&filename)
    .bind(&mime)
    .bind(bytes.len() as i64)
    .bind(user_id)
    .execute(db)
    .await?;
    Ok(id)
}

/// Read a file of this household.
pub async fn content(
    db: &PgPool,
    storage: &Storage,
    household_id: Uuid,
    file_id: Uuid,
) -> Result<FileContent> {
    let row: Option<(String, String, String)> = sqlx::query_as(
        "SELECT storage_key, mime, filename FROM files WHERE id = $1 AND household_id = $2",
    )
    .bind(file_id)
    .bind(household_id)
    .fetch_optional(db)
    .await?;
    let (key, mime, filename) = row.ok_or_else(|| Error::not_found("file"))?;
    let bytes = storage.get(&key).await.map_err(|e| match e {
        homy_storage::StorageError::NotFound => Error::not_found("file"),
        e => Error::internal(e),
    })?;
    Ok(FileContent {
        bytes,
        mime,
        filename,
    })
}

/// Delete a `files` row nothing references any more, and its blob when no row uses it.
pub async fn release(db: &PgPool, storage: &Storage, file_id: Uuid) -> Result<()> {
    let key: Option<(String,)> = sqlx::query_as(
        "DELETE FROM files f WHERE f.id = $1
           AND NOT EXISTS (SELECT 1 FROM documents d WHERE d.file_id = f.id)
           AND NOT EXISTS (SELECT 1 FROM inbox_items i WHERE i.file_id = f.id)
         RETURNING f.storage_key",
    )
    .bind(file_id)
    .fetch_optional(db)
    .await?;
    if let Some((key,)) = key {
        let (others,): (i64,) = sqlx::query_as("SELECT count(*) FROM files WHERE storage_key = $1")
            .bind(&key)
            .fetch_one(db)
            .await?;
        if others == 0
            && let Err(e) = storage.delete(&key).await
        {
            tracing::warn!("could not delete blob {key}: {e}");
        }
    }
    Ok(())
}
