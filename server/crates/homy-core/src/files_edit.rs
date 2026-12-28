//! Changing the content of a file in the app, and its earlier versions.
//!
//! A save stores a new file and puts it in place of the current one, which becomes a version. A save
//! names the file it started from: when the item has another one meanwhile, nothing is changed and
//! the member is told. The first version (the original) stays as long as the file; the others are
//! kept for [`KEEP_DAYS`] days, at most [`KEEP`] of them.

use crate::files::{self, FileContent};
use crate::spaces::{self, Viewer};
use crate::storage::place;
use crate::{Error, Result, Stores, new_id, photos};
use bytes::Bytes;
use chrono::{DateTime, Utc};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool};
use std::time::Duration;
use utoipa::ToSchema;
use uuid::Uuid;

/// Versions kept besides the original.
pub const KEEP: i64 = 20;
/// Days a version is kept once replaced.
pub const KEEP_DAYS: i32 = 90;
/// Desktop apps save over a file again and again: within this many minutes, it is one version.
const AUTOSAVE_MINUTES: i32 = 10;

/// What has a file that can be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A file of the Files area.
    File(Uuid),
    Document(Uuid),
    /// Only the member who added it changes it, and sees its versions.
    Photo(Uuid),
}

impl Target {
    fn table(self) -> &'static str {
        match self {
            Target::File(_) => "drive_files",
            Target::Document(_) => "documents",
            Target::Photo(_) => "photos",
        }
    }
    fn id(self) -> Uuid {
        match self {
            Target::File(id) | Target::Document(id) | Target::Photo(id) => id,
        }
    }
}

pub struct Save {
    /// The file the change started from; `None` replaces whatever is there.
    pub base: Option<Uuid>,
    pub filename: String,
    pub mime: String,
    pub bytes: Bytes,
    /// Saved by a desktop app on its own, maybe every few seconds.
    pub autosave: bool,
}

/// The file an item has after a save.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub struct Saved {
    /// To name as the base of the next save.
    pub file_id: Uuid,
    pub size: i64,
}

/// A file's content at some point.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct FileVersion {
    pub id: Uuid,
    /// When this content was saved.
    pub saved_at: DateTime<Utc>,
    /// Who saved it.
    pub saved_by: Option<String>,
    pub size: i64,
    /// The file as it was before the first change: never cleaned up.
    pub is_original: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct FileVersions {
    /// The current content (`id` is the file's).
    pub current: FileVersion,
    /// Earlier ones, newest first.
    pub earlier: Vec<FileVersion>,
    /// It is in a folder Homy only reads: its content can't be replaced, only copied.
    pub imported: bool,
}

#[derive(FromRow)]
struct Current {
    file_id: Uuid,
    space_id: Uuid,
    sha256: String,
    filename: String,
    mime: String,
    imported: bool,
    /// Saved by this member moments ago, over an earlier version.
    just_saved: bool,
    has_versions: bool,
}

/// The item's file, when the member may change it.
async fn current(db: &PgPool, v: &Viewer, t: Target) -> Result<Current> {
    spaces::editable_space(db, v, t.table(), t.id()).await?;
    let more = match t {
        Target::File(_) => "AND t.deleted_at IS NULL",
        // Not even the household's owner changes someone else's photo.
        Target::Photo(_) => {
            let by: Option<Uuid> =
                sqlx::query_scalar("SELECT created_by FROM photos WHERE id = $1")
                    .bind(t.id())
                    .fetch_one(db)
                    .await?;
            if by.is_none() || by != v.user_id {
                return Err(Error::Forbidden(
                    "Only the member who added a photo can edit it.".into(),
                ));
            }
            ""
        }
        Target::Document(_) => "",
    };
    sqlx::query_as(&format!(
        "SELECT t.file_id, t.space_id, f.sha256, f.filename, f.mime,
                f.import_id IS NOT NULL AS imported,
                f.created_by IS NOT DISTINCT FROM $3
                    AND f.created_at > now() - make_interval(mins => $4) AS just_saved,
                EXISTS (SELECT 1 FROM file_versions x WHERE x.of_file_id = f.id) AS has_versions
         FROM {} t JOIN files f ON f.id = t.file_id
         WHERE t.id = $1 AND t.household_id = $2 {more}",
        t.table()
    ))
    .bind(t.id())
    .bind(v.household_id)
    .bind(v.user_id)
    .bind(AUTOSAVE_MINUTES)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("file"))
}

fn changed() -> Error {
    Error::Changed("This file was changed since you opened it.".into())
}

/// Check that the item can be changed in place, and is still the one the member opened. Returns its
/// file.
pub async fn check(db: &PgPool, v: &Viewer, t: Target, base: Option<Uuid>) -> Result<Uuid> {
    let cur = current(db, v, t).await?;
    editable(&cur, base)?;
    Ok(cur.file_id)
}

fn editable(cur: &Current, base: Option<Uuid>) -> Result<()> {
    if cur.imported {
        return Err(Error::Forbidden(
            "This file is in a folder Homy only reads: save a copy instead.".into(),
        ));
    }
    if base.is_some_and(|b| b != cur.file_id) {
        return Err(changed());
    }
    Ok(())
}

/// Put new content in place of the item's file, which becomes an earlier version.
pub async fn save(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    t: Target,
    input: Save,
) -> Result<Saved> {
    let cur = current(db, v, t).await?;
    editable(&cur, input.base)?;
    let size = input.bytes.len() as i64;
    if format!("{:x}", Sha256::digest(&input.bytes)) == cur.sha256 {
        return Ok(Saved {
            file_id: cur.file_id,
            size,
        });
    }
    let new = files::store(
        db,
        storage,
        v.household_id,
        v.user_id,
        cur.space_id,
        &input.filename,
        Some(&input.mime),
        input.bytes,
    )
    .await?;
    let keep = !(input.autosave && cur.just_saved && cur.has_versions);
    let mut tx = db.begin().await?;
    let swapped = sqlx::query(&format!(
        "UPDATE {} SET file_id = $2 WHERE id = $1 AND file_id = $3",
        t.table()
    ))
    .bind(t.id())
    .bind(new)
    .bind(cur.file_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if swapped == 0 {
        tx.rollback().await?;
        files::release(db, storage, new).await?;
        return Err(changed());
    }
    sqlx::query("UPDATE file_versions SET of_file_id = $2 WHERE of_file_id = $1")
        .bind(cur.file_id)
        .bind(new)
        .execute(&mut *tx)
        .await?;
    if keep {
        sqlx::query(
            "INSERT INTO file_versions (id, household_id, of_file_id, file_id, is_original, private_to)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(new_id())
        .bind(v.household_id)
        .bind(new)
        .bind(cur.file_id)
        .bind(!cur.has_versions)
        .bind(matches!(t, Target::Photo(_)).then_some(v.user_id).flatten())
        .execute(&mut *tx)
        .await?;
    }
    let derived = match t {
        Target::Photo(id) => photos::file_changed(&mut tx, v.household_id, id, cur.file_id).await?,
        _ => Vec::new(),
    };
    tx.commit().await?;
    for d in derived {
        files::release(db, storage, d).await?;
    }
    if keep {
        // Its name on a connected storage is for the new file.
        place::queue(db, v.household_id, &[cur.file_id], Duration::ZERO).await?;
    } else {
        files::release(db, storage, cur.file_id).await?;
    }
    if let Target::Document(id) = t {
        crate::documents::file_changed(db, v.household_id, id).await?;
    }
    Ok(Saved { file_id: new, size })
}

/// The current content of an item and its earlier ones.
pub async fn versions(db: &PgPool, v: &Viewer, t: Target) -> Result<FileVersions> {
    let cur = current(db, v, t).await?;
    let now: FileVersion = sqlx::query_as(
        "SELECT f.id, f.created_at AS saved_at, u.name AS saved_by, f.size_bytes AS size,
                false AS is_original
         FROM files f LEFT JOIN users u ON u.id = f.created_by WHERE f.id = $1",
    )
    .bind(cur.file_id)
    .fetch_one(db)
    .await?;
    let earlier = sqlx::query_as(
        "SELECT x.id, f.created_at AS saved_at, u.name AS saved_by, f.size_bytes AS size,
                x.is_original
         FROM file_versions x JOIN files f ON f.id = x.file_id
         LEFT JOIN users u ON u.id = f.created_by
         WHERE x.of_file_id = $1 AND (x.private_to IS NULL OR x.private_to = $2)
         ORDER BY x.replaced_at DESC",
    )
    .bind(cur.file_id)
    .bind(v.user_id)
    .fetch_all(db)
    .await?;
    Ok(FileVersions {
        current: now,
        earlier,
        imported: cur.imported,
    })
}

/// An earlier version, as a file.
pub async fn version_content(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    t: Target,
    version: Uuid,
) -> Result<FileContent> {
    let cur = current(db, v, t).await?;
    let file: Uuid = sqlx::query_scalar(
        "SELECT file_id FROM file_versions
         WHERE id = $1 AND of_file_id = $2 AND (private_to IS NULL OR private_to = $3)",
    )
    .bind(version)
    .bind(cur.file_id)
    .bind(v.user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("version"))?;
    files::content(db, storage, v.household_id, file).await
}

/// Put an earlier version back. What it replaces becomes a version, so this can be undone too.
pub async fn restore(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    t: Target,
    version: Uuid,
) -> Result<Saved> {
    let f = version_content(db, storage, v, t, version).await?;
    save(
        db,
        storage,
        v,
        t,
        Save {
            base: None,
            filename: f.filename,
            mime: f.mime,
            bytes: f.bytes,
            autosave: false,
        },
    )
    .await
}

/// The name and type a save keeps when it doesn't say otherwise.
pub async fn name_of(db: &PgPool, v: &Viewer, t: Target) -> Result<(String, String)> {
    let cur = current(db, v, t).await?;
    Ok((cur.filename, cur.mime))
}

/// The item's file with its name and type, when the member may edit it.
pub(crate) async fn file_of(db: &PgPool, v: &Viewer, t: Target) -> Result<(Uuid, String, String)> {
    let cur = current(db, v, t).await?;
    Ok((cur.file_id, cur.filename, cur.mime))
}

/// The versions of `from` go with the file `to` now has: the item was moved to another app, which
/// stored it again.
pub(crate) async fn follow(db: &PgPool, from: Uuid, to: Target) -> Result<()> {
    sqlx::query(&format!(
        "UPDATE file_versions x SET of_file_id = t.file_id FROM {} t
         WHERE x.of_file_id = $1 AND t.id = $2 AND t.file_id <> $1",
        to.table()
    ))
    .bind(from)
    .bind(to.id())
    .execute(db)
    .await?;
    sqlx::query(&format!(
        "UPDATE files f SET space_id = t.space_id FROM {} t, file_versions x
         WHERE t.id = $1 AND x.of_file_id = t.file_id AND f.id = x.file_id",
        to.table()
    ))
    .bind(to.id())
    .execute(db)
    .await?;
    Ok(())
}

/// The files kept as versions of `file`.
pub(crate) async fn version_files(db: &PgPool, file: Uuid) -> Result<Vec<Uuid>> {
    Ok(
        sqlx::query_scalar("SELECT file_id FROM file_versions WHERE of_file_id = $1")
            .bind(file)
            .fetch_all(db)
            .await?,
    )
}

/// Delete the versions past [`KEEP`] and [`KEEP_DAYS`], in every household. Originals stay.
pub async fn sweep(db: &PgPool, storage: &Stores) -> Result<usize> {
    let old: Vec<Uuid> = sqlx::query_scalar(
        "DELETE FROM file_versions WHERE id IN (
             SELECT id FROM (
                 SELECT id, replaced_at,
                        row_number() OVER (PARTITION BY of_file_id ORDER BY replaced_at DESC) AS n
                 FROM file_versions WHERE NOT is_original
             ) x WHERE n > $1 OR replaced_at < now() - make_interval(days => $2)
         ) RETURNING file_id",
    )
    .bind(KEEP)
    .bind(KEEP_DAYS)
    .fetch_all(db)
    .await?;
    for f in &old {
        files::release(db, storage, *f).await?;
    }
    Ok(old.len())
}
