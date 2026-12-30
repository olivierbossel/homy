//! A member's data in a `.homy` archive: export what is theirs, import it into another household
//! or installation.
//!
//! The archive is a zip: `manifest.json`, `data/<table>.ndjson` (rows as the database returns
//! them, minus `household_id`) and `files/<sha256>` (each blob once). [`tables::TABLES`] says
//! which tables go in and how their rows point to each other.

pub mod export;
pub mod import;
pub mod tables;

use crate::error::{Error, Result};
use crate::storage::Stores;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use std::path::PathBuf;
use utoipa::ToSchema;
use uuid::Uuid;

pub const EXPORT_JOB: &str = "portable.export";
pub const IMPORT_JOB: &str = "portable.import";
/// The archive format this server writes, and the newest it reads.
pub const FORMAT: i64 = 1;

/// Whether an upload is a Homy archive (it may be larger than other uploads).
pub fn is_archive(filename: &str) -> bool {
    filename.to_ascii_lowercase().ends_with(".homy")
}

/// What an export holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    /// The member's own space, and what they added to the Family and shared spaces.
    Mine,
    /// Everything the member can see.
    Everything,
}

/// An export of a member's data, or of a former member's space for the owner.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct DataExport {
    pub id: Uuid,
    /// `mine`, `everything` or `space` (a former member's, by the owner).
    pub scope: String,
    /// `queued`, `running`, `ready` or `failed`.
    pub status: String,
    pub size_bytes: Option<i64>,
    /// Rows per table.
    #[schema(value_type = Object)]
    pub counts: Value,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub expires_at: DateTime<Utc>,
    /// The secret of the download link, `GET /portability/exports/{id}/download?key=…`, for the
    /// member who asked for the export.
    pub download_key: String,
}

/// An import of a `.homy` archive.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct DataImport {
    pub id: Uuid,
    /// `mine` or `family`.
    pub target: String,
    pub filename: String,
    /// `queued`, `running`, `done` or `failed`.
    pub status: String,
    /// `{ "imported": {table: n}, "skipped": {table: {reason: n}}, "waiting": n }`: records of external
    /// apps wait until the owner adds their app.
    #[schema(value_type = Object)]
    pub summary: Value,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

/// The first entry of an archive.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub format: i64,
    pub exported_at: DateTime<Utc>,
    pub member: ManifestMember,
    pub household: String,
    pub scope: String,
    /// The spaces the rows are in, so the importer can rebuild shared spaces.
    pub spaces: Vec<ManifestSpace>,
    pub counts: std::collections::BTreeMap<String, i64>,
    /// Total size of the files in the archive.
    pub files_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestMember {
    pub name: String,
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestSpace {
    pub id: Uuid,
    /// `family`, `personal` or `shared`.
    pub kind: String,
    pub name: Option<String>,
    /// Its icon; archives made before spaces had one carry none.
    #[serde(default)]
    pub icon: Option<String>,
}

fn dir(storage: &Stores, kind: &str) -> PathBuf {
    storage.data_dir().join(kind)
}

pub(crate) fn export_path(storage: &Stores, id: Uuid) -> PathBuf {
    dir(storage, "exports").join(format!("{id}.homy"))
}

pub(crate) fn import_path(storage: &Stores, id: Uuid) -> PathBuf {
    dir(storage, "imports").join(format!("{id}.homy"))
}

const EXPORT_COLS: &str = "id, scope, status, size_bytes, counts, error, created_at, finished_at, \
     expires_at, download_key";
const IMPORT_COLS: &str = "id, target, filename, status, summary, error, created_at, finished_at";

/// Ask for an export of the member's data; the job builds it.
pub async fn request_export(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Uuid,
    scope: Scope,
) -> Result<DataExport> {
    queue_export(
        db,
        storage,
        household_id,
        user_id,
        match scope {
            Scope::Mine => "mine",
            Scope::Everything => "everything",
        },
        None,
    )
    .await
}

/// The owner exports what a former member left, to hand it to them.
pub async fn request_space_export(
    db: &PgPool,
    storage: &Stores,
    ctx: &crate::auth::AuthContext,
    space: Uuid,
) -> Result<DataExport> {
    ctx.require(crate::households::Role::Owner)?;
    let found: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM spaces WHERE id = $1 AND household_id = $2 AND kind = 'personal'
           AND archived_at IS NOT NULL",
    )
    .bind(space)
    .bind(ctx.household_id)
    .fetch_optional(db)
    .await?;
    found.ok_or_else(|| Error::not_found("space"))?;
    queue_export(
        db,
        storage,
        ctx.household_id,
        ctx.user_id,
        "space",
        Some(space),
    )
    .await
}

async fn queue_export(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Uuid,
    scope: &str,
    space: Option<Uuid>,
) -> Result<DataExport> {
    sweep(db, storage, household_id).await?;
    let id = crate::new_id();
    let mut tx = db.begin().await?;
    let row = sqlx::query_as::<_, DataExport>(&format!(
        "INSERT INTO data_exports (id, household_id, user_id, scope, space_id, download_key)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING {EXPORT_COLS}"
    ))
    .bind(id)
    .bind(household_id)
    .bind(user_id)
    .bind(scope)
    .bind(space)
    .bind(crate::auth::generate_token("").0)
    .fetch_one(&mut *tx)
    .await?;
    homy_jobs::enqueue(
        &mut *tx,
        homy_jobs::NewJob::new(EXPORT_JOB, serde_json::json!({ "export_id": id }))
            .household(household_id),
    )
    .await?;
    tx.commit().await?;
    Ok(row)
}

/// The member's exports that haven't expired, newest first.
pub async fn exports(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<DataExport>> {
    sweep(db, storage, household_id).await?;
    Ok(sqlx::query_as(&format!(
        "SELECT {EXPORT_COLS} FROM data_exports WHERE household_id = $1 AND user_id = $2
         ORDER BY created_at DESC LIMIT 20"
    ))
    .bind(household_id)
    .bind(user_id)
    .fetch_all(db)
    .await?)
}

/// The archive of a ready export, for its download link: its path and a file name. A wrong key
/// answers 404, like an export that doesn't exist.
pub async fn download(
    db: &PgPool,
    storage: &Stores,
    id: Uuid,
    key: &str,
) -> Result<(PathBuf, String)> {
    let found: Option<(String, DateTime<Utc>)> = sqlx::query_as(
        "SELECT status, created_at FROM data_exports
         WHERE id = $1 AND download_key = $2 AND expires_at > now()",
    )
    .bind(id)
    .bind(key)
    .fetch_optional(db)
    .await?;
    let Some((status, created)) = found else {
        return Err(Error::not_found("export"));
    };
    if status != "ready" {
        return Err(Error::Conflict("the export isn't ready yet".into()));
    }
    Ok((
        export_path(storage, id),
        format!("homy-{}.homy", created.format("%Y-%m-%d")),
    ))
}

/// Delete an export of this member and its archive.
pub async fn delete_export(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Uuid,
    id: Uuid,
) -> Result<()> {
    let n = sqlx::query(
        "DELETE FROM data_exports WHERE id = $1 AND household_id = $2 AND user_id = $3",
    )
    .bind(id)
    .bind(household_id)
    .bind(user_id)
    .execute(db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(Error::not_found("export"));
    }
    remove(export_path(storage, id)).await
}

/// Drop expired exports of a household and their archives.
async fn sweep(db: &PgPool, storage: &Stores, household_id: Uuid) -> Result<()> {
    let gone: Vec<Uuid> = sqlx::query_scalar(
        "DELETE FROM data_exports WHERE household_id = $1 AND expires_at <= now() RETURNING id",
    )
    .bind(household_id)
    .fetch_all(db)
    .await?;
    for id in gone {
        remove(export_path(storage, id)).await?;
    }
    Ok(())
}

async fn remove(path: PathBuf) -> Result<()> {
    match tokio::fs::remove_file(path).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::internal(e)),
        _ => Ok(()),
    }
}

/// Import a complete upload (a `.homy` archive) into `target` (`mine`, or `family` for owners
/// and admins); the job does the work.
pub async fn request_import(
    db: &PgPool,
    storage: &Stores,
    ctx: &crate::auth::AuthContext,
    upload_id: Uuid,
    target: &str,
) -> Result<DataImport> {
    match target {
        "mine" => {}
        "family" => ctx.require(crate::households::Role::Admin)?,
        _ => return Err(Error::validation("target must be mine or family")),
    }
    let id = crate::new_id();
    let dest = import_path(storage, id);
    let filename =
        crate::uploads::take_file(db, storage, ctx.household_id, ctx.user_id, upload_id, &dest)
            .await?;
    let mut tx = db.begin().await?;
    let row = sqlx::query_as::<_, DataImport>(&format!(
        "INSERT INTO data_imports (id, household_id, user_id, target, filename)
         VALUES ($1, $2, $3, $4, $5) RETURNING {IMPORT_COLS}"
    ))
    .bind(id)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(target)
    .bind(&filename)
    .fetch_one(&mut *tx)
    .await?;
    homy_jobs::enqueue(
        &mut *tx,
        homy_jobs::NewJob::new(IMPORT_JOB, serde_json::json!({ "import_id": id }))
            .household(ctx.household_id),
    )
    .await?;
    tx.commit().await?;
    Ok(row)
}

/// The member's imports, newest first.
pub async fn imports(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<Vec<DataImport>> {
    Ok(sqlx::query_as(&format!(
        "SELECT {IMPORT_COLS} FROM data_imports WHERE household_id = $1 AND user_id = $2
         ORDER BY created_at DESC LIMIT 20"
    ))
    .bind(household_id)
    .bind(user_id)
    .fetch_all(db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_archive_from_before_space_looks_still_reads() {
        let s: ManifestSpace = serde_json::from_value(serde_json::json!({
            "id": Uuid::nil(), "kind": "shared", "name": "Parents"
        }))
        .unwrap();
        assert!(s.icon.is_none());
    }

    #[test]
    fn an_archive_with_a_space_color_still_reads() {
        let s: ManifestSpace = serde_json::from_value(serde_json::json!({
            "id": Uuid::nil(), "kind": "shared", "name": "Parents", "color": "pink", "icon": "gift"
        }))
        .unwrap();
        assert_eq!(s.icon.as_deref(), Some("gift"));
    }
}
