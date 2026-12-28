//! Folders already on a connected storage, indexed in place.
//!
//! An owner points Homy at a folder of a storage (`/photo/2019` on the NAS) and says what it holds
//! (photos or documents) and whose space it belongs to. A scan lists it and adds each new file as
//! a photo or a document, without copying it: the `files` row points at the file where it is
//! (`storage_key` = `/` + its path from the storage's top). The usual pipelines then make
//! thumbnails, read EXIF dates and index text.
//!
//! Imported files are the household's own files: Homy never moves, renames or encrypts them.
//! Deleting one in Homy only hides it (a rescan won't bring it back), unless the import is set to
//! delete files on the storage too. Scans run hourly and on demand; a changed file (size or
//! modification time) is processed again, a file gone from the storage leaves Homy.

use super::{Stores, place};
use crate::apps::AppId;
use crate::apps::documents::{INDEX_JOB, title_from_filename};
use crate::apps::photos::{self, THUMB_JOB};
use crate::auth::AuthContext;
use crate::households::Role;
use crate::{Error, Result, files, new_id};
use chrono::{DateTime, Utc};
use homy_storage::Entry;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgPool};
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use utoipa::ToSchema;
use uuid::Uuid;

pub const SCAN_JOB: &str = "storage.import_scan";
/// How often imported folders are scanned again.
pub const RESCAN_EVERY: Duration = Duration::from_secs(3600);
/// Larger files are left out: every pipeline reads a file whole.
pub const MAX_FILE_BYTES: u64 = 1 << 30;

/// What an imported folder holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ImportTarget {
    Photos,
    Documents,
}

impl ImportTarget {
    fn as_str(self) -> &'static str {
        match self {
            ImportTarget::Photos => "photos",
            ImportTarget::Documents => "documents",
        }
    }
    fn app(self) -> AppId {
        match self {
            ImportTarget::Photos => AppId::Photos,
            ImportTarget::Documents => AppId::Documents,
        }
    }
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Import {
    pub id: Uuid,
    pub location_id: Uuid,
    pub location_name: String,
    /// From the storage's top, like `photo/2019`; empty for the whole storage.
    pub path: String,
    /// `photos` or `documents`.
    pub target: String,
    /// The space the items go to.
    pub space_id: Uuid,
    /// The member whose personal space that is; `null` for Family.
    pub owner_id: Option<Uuid>,
    pub owner_name: Option<String>,
    pub delete_files: bool,
    /// `queued`, `scanning`, `ok` or `unreachable`.
    pub status: String,
    pub last_error: Option<String>,
    pub scanned_at: Option<DateTime<Utc>>,
    pub files: i64,
    pub bytes: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct NewImport {
    /// A folder of the storage, from its top: `photo/2019`.
    pub path: String,
    pub target: ImportTarget,
    /// The member whose personal space the items go to; Family when unset.
    pub owner_id: Option<Uuid>,
    /// Deleting an item in Homy also deletes its file on the storage.
    #[serde(default)]
    pub delete_files: bool,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct UpdateImport {
    pub delete_files: Option<bool>,
}

const SELECT: &str = "SELECT i.id, i.location_id, l.name AS location_name, i.path, i.target,
        i.space_id, s.owner_user_id AS owner_id, u.name AS owner_name, i.delete_files, i.status, i.last_error, i.scanned_at,
        (SELECT count(*) FROM files f WHERE f.import_id = i.id) AS files,
        (SELECT coalesce(sum(size_bytes), 0)::BIGINT FROM files f WHERE f.import_id = i.id) AS bytes,
        i.created_at
     FROM storage_imports i
     JOIN storage_locations l ON l.id = i.location_id
     JOIN spaces s ON s.id = i.space_id
     LEFT JOIN users u ON u.id = s.owner_user_id";

/// `" /photo//2019/ "` → `photo/2019`; refuses `..`.
pub fn clean_path(path: &str) -> Result<String> {
    let parts: Vec<&str> = path
        .trim()
        .split(['/', '\\'])
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    if parts.contains(&"..") {
        return Err(Error::validation("use a folder path without `..`"));
    }
    Ok(parts.join("/"))
}

pub async fn list(db: &PgPool, ctx: &AuthContext) -> Result<Vec<Import>> {
    ctx.require(Role::Owner)?;
    Ok(sqlx::query_as(&format!(
        "{SELECT} WHERE i.household_id = $1 ORDER BY i.created_at"
    ))
    .bind(ctx.household_id)
    .fetch_all(db)
    .await?)
}

async fn get(db: &PgPool, household: Uuid, id: Uuid) -> Result<Import> {
    sqlx::query_as(&format!("{SELECT} WHERE i.id = $1 AND i.household_id = $2"))
        .bind(id)
        .bind(household)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("import"))
}

/// Index a folder of a storage; its first scan starts at once.
pub async fn create(
    db: &PgPool,
    ctx: &AuthContext,
    location: Uuid,
    input: NewImport,
) -> Result<Import> {
    ctx.require(Role::Owner)?;
    let root: Option<String> = sqlx::query_scalar(
        "SELECT root FROM storage_locations WHERE id = $1 AND household_id = $2",
    )
    .bind(location)
    .bind(ctx.household_id)
    .fetch_optional(db)
    .await?;
    let root = root.ok_or_else(|| Error::not_found("storage"))?;
    if !ctx.apps.contains(input.target.app()) {
        return Err(Error::validation(format!(
            "turn on {} first",
            match input.target {
                ImportTarget::Photos => "Photos",
                ImportTarget::Documents => "Documents",
            }
        )));
    }
    let path = clean_path(&input.path)?;
    let root = clean_path(&root)?;
    if !root.is_empty() && (path == root || path.starts_with(&format!("{root}/"))) {
        return Err(Error::validation(
            "that's the folder where Homy keeps its own files: choose another one",
        ));
    }
    let space = match input.owner_id {
        Some(owner) => crate::spaces::personal_of(db, ctx.household_id, owner)
            .await
            .map_err(|_| Error::validation("that person isn't in this household"))?,
        None => crate::spaces::family_of(db, ctx.household_id).await?,
    };
    let id = new_id();
    let inserted = sqlx::query(
        "INSERT INTO storage_imports (id, household_id, location_id, path, target, space_id,
                                      delete_files, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (location_id, path) DO NOTHING",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(location)
    .bind(&path)
    .bind(input.target.as_str())
    .bind(space)
    .bind(input.delete_files)
    .bind(ctx.user_id)
    .execute(db)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(Error::Conflict("this folder is imported already".into()));
    }
    queue_scan(db, ctx.household_id, id, true).await?;
    get(db, ctx.household_id, id).await
}

pub async fn update(
    db: &PgPool,
    ctx: &AuthContext,
    id: Uuid,
    input: UpdateImport,
) -> Result<Import> {
    ctx.require(Role::Owner)?;
    get(db, ctx.household_id, id).await?;
    sqlx::query(
        "UPDATE storage_imports SET delete_files = coalesce($2, delete_files) WHERE id = $1",
    )
    .bind(id)
    .bind(input.delete_files)
    .execute(db)
    .await?;
    get(db, ctx.household_id, id).await
}

/// Scan again now.
pub async fn rescan(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<Import> {
    ctx.require(Role::Owner)?;
    get(db, ctx.household_id, id).await?;
    queue_scan(db, ctx.household_id, id, true).await?;
    get(db, ctx.household_id, id).await
}

/// Stop indexing the folder and take its items out of Homy. The files stay on the storage.
pub async fn delete(db: &PgPool, stores: &Stores, ctx: &AuthContext, id: Uuid) -> Result<()> {
    ctx.require(Role::Owner)?;
    get(db, ctx.household_id, id).await?;
    let files: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM files WHERE import_id = $1")
        .bind(id)
        .fetch_all(db)
        .await?;
    for file in files {
        remove_items(db, stores, file).await?;
    }
    sqlx::query("DELETE FROM storage_imports WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Called when an imported file is no longer used in Homy: a rescan must not add it again, and
/// the file goes from the storage too if the import says so.
pub(crate) async fn forget_file(
    db: &PgPool,
    import: Uuid,
    location: Uuid,
    key: &str,
) -> Result<()> {
    let path = key.trim_start_matches('/');
    sqlx::query(
        "INSERT INTO storage_import_skips (import_id, path) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(import)
    .bind(path)
    .execute(db)
    .await?;
    let delete: bool = sqlx::query_scalar("SELECT delete_files FROM storage_imports WHERE id = $1")
        .bind(import)
        .fetch_optional(db)
        .await?
        .unwrap_or(false);
    if delete {
        place::queue_delete(db, location, key).await?;
    }
    Ok(())
}

/// Take a file's photo or document out of Homy, leaving the file itself where it is.
async fn remove_items(db: &PgPool, stores: &Stores, file: Uuid) -> Result<()> {
    let derived: Vec<[Option<Uuid>; 4]> =
        sqlx::query_as::<_, (Option<Uuid>, Option<Uuid>, Option<Uuid>, Option<Uuid>)>(
            "DELETE FROM photos WHERE file_id = $1
         RETURNING thumb_file_id, preview_file_id, motion_file_id, video_file_id",
        )
        .bind(file)
        .fetch_all(db)
        .await?
        .into_iter()
        .map(|(t, p, m, v)| [t, p, m, v])
        .collect();
    sqlx::query("DELETE FROM documents WHERE file_id = $1")
        .bind(file)
        .execute(db)
        .await?;
    sqlx::query("DELETE FROM files WHERE id = $1")
        .bind(file)
        .execute(db)
        .await?;
    for d in derived.into_iter().flatten().flatten() {
        files::release(db, stores, d).await?;
    }
    Ok(())
}

/// `requested`: a member asked for it now, even when scans are turned off.
async fn queue_scan(db: &PgPool, household: Uuid, id: Uuid, requested: bool) -> Result<()> {
    let queued: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM jobs WHERE kind = $1 AND status = 'queued'
                          AND payload->>'import_id' = $2::text)",
    )
    .bind(SCAN_JOB)
    .bind(id)
    .fetch_one(db)
    .await?;
    if !queued {
        let mut job = homy_jobs::NewJob::new(SCAN_JOB, json!({ "import_id": id }))
            .household(household)
            .max_attempts(3);
        job.requested = requested;
        if homy_jobs::enqueue(db, job).await?.is_none() {
            return Ok(()); // turned off
        }
    }
    sqlx::query(
        "UPDATE storage_imports SET status = 'queued' WHERE id = $1 AND status <> 'scanning'",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

/// The scan was stopped: what it found so far stays, the next one finds the rest.
pub(crate) async fn stopped(db: &PgPool, id: Uuid) -> Result<()> {
    finish(db, id, "ok", Some("the last scan was stopped"))
        .await
        .map(|_| ())
}

/// Queue a scan of every import not scanned for an hour.
pub async fn rescan_due(db: &PgPool) -> Result<()> {
    let due: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, household_id FROM storage_imports
         WHERE status <> 'scanning'
           AND (scanned_at IS NULL OR scanned_at < now() - make_interval(secs => $1))",
    )
    .bind(RESCAN_EVERY.as_secs() as f64)
    .fetch_all(db)
    .await?;
    for (id, household) in due {
        queue_scan(db, household, id, false).await?;
    }
    Ok(())
}

/// Names that are never imported: hidden files and what NAS and desktops leave around.
pub(super) fn ignored(segment: &str) -> bool {
    segment.starts_with('.')
        || segment.starts_with('@')
        || segment.starts_with('#')
        || segment.starts_with("~$")
        || matches!(
            segment.to_ascii_lowercase().as_str(),
            "thumbs.db" | "desktop.ini" | "$recycle.bin" | "lost+found"
        )
}

/// What the scan keeps of a listed file.
fn wanted(e: &Entry, target: ImportTarget, root: &str) -> Option<String> {
    if e.path.split('/').any(ignored) || e.meta.size == 0 || e.meta.size > MAX_FILE_BYTES {
        return None;
    }
    if !root.is_empty() && (e.path.starts_with(&format!("{root}/"))) {
        return None; // Homy's own files on this storage
    }
    let name = e.path.rsplit('/').next().unwrap_or(&e.path);
    let mime = files::guess_mime(name, None);
    match target {
        ImportTarget::Photos if !photos::accepts(&mime) => None,
        _ => Some(mime),
    }
}

#[derive(FromRow)]
struct ImportRow {
    household_id: Uuid,
    location_id: Uuid,
    path: String,
    target: String,
    space_id: Uuid,
    created_by: Option<Uuid>,
    root: String,
}

#[derive(FromRow)]
struct Known {
    id: Uuid,
    storage_key: String,
    size_bytes: i64,
    source_modified: Option<i64>,
}

/// What a scan did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ScanResult {
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
}

/// List the folder and bring Homy in line with it.
pub async fn scan(db: &PgPool, stores: &Stores, id: Uuid) -> Result<ScanResult> {
    let row: Option<ImportRow> = sqlx::query_as(
        "SELECT i.household_id, i.location_id, i.path, i.target, i.space_id, i.created_by, l.root
         FROM storage_imports i JOIN storage_locations l ON l.id = i.location_id
         WHERE i.id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some(row) = row else {
        return Ok(ScanResult::default()); // removed meanwhile
    };
    let target = match row.target.as_str() {
        "photos" => ImportTarget::Photos,
        _ => ImportTarget::Documents,
    };
    let apps = crate::apps::enabled(db, row.household_id).await?;
    if !apps.contains(target.app()) {
        return finish(
            db,
            id,
            "ok",
            Some("the app is turned off: nothing was scanned"),
        )
        .await;
    }
    sqlx::query("UPDATE storage_imports SET status = 'scanning' WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;

    let listed = match stores.location_top(db, row.location_id).await {
        Ok(storage) => storage.list(&row.path).await.map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    let listed = match listed {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!(import = %id, "import scan: {e}");
            return finish(db, id, "unreachable", Some(&e)).await;
        }
    };
    let root = clean_path(&row.root).unwrap_or_default();
    let found: Vec<(String, &Entry, String)> = listed
        .iter()
        .filter_map(|e| wanted(e, target, &root).map(|mime| (format!("/{}", e.path), e, mime)))
        .collect();

    let known: Vec<Known> = sqlx::query_as(
        "SELECT id, storage_key, size_bytes, source_modified FROM files WHERE import_id = $1",
    )
    .bind(id)
    .fetch_all(db)
    .await?;
    let skips: HashSet<String> = sqlx::query_scalar::<_, String>(
        "SELECT path FROM storage_import_skips WHERE import_id = $1",
    )
    .bind(id)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let by_key: HashMap<&str, &Known> = known.iter().map(|k| (k.storage_key.as_str(), k)).collect();

    let mut result = ScanResult::default();
    let mut folders = FolderCache::default();
    let mut seen: HashSet<&str> = HashSet::new();
    let job = homy_jobs::current();
    for (i, (key, entry, mime)) in found.iter().enumerate() {
        job.set(i as i64, found.len() as i64);
        seen.insert(key.as_str());
        let size = entry.meta.size as i64;
        match by_key.get(key.as_str()) {
            Some(k) if k.size_bytes == size && k.source_modified == entry.meta.modified => {}
            Some(k) => {
                changed(
                    db,
                    stores,
                    row.household_id,
                    k.id,
                    size,
                    entry.meta.modified,
                )
                .await?;
                result.changed += 1;
            }
            None if skips.contains(&key[1..]) => {}
            None => {
                let rel = entry
                    .path
                    .strip_prefix(&row.path)
                    .unwrap_or(&entry.path)
                    .trim_start_matches('/');
                add(db, &row, id, target, key, rel, entry, mime, &mut folders).await?;
                result.added += 1;
            }
        }
    }

    let gone: Vec<&Known> = known
        .iter()
        .filter(|k| !seen.contains(k.storage_key.as_str()))
        .collect();
    // An empty listing of a folder that had files is more likely an unmounted share than a
    // deleted library: keep everything and say so.
    if found.is_empty() && !known.is_empty() {
        return finish(
            db,
            id,
            "ok",
            Some("the folder looks empty on the storage: nothing was removed"),
        )
        .await
        .map(|_| result);
    }
    for k in gone {
        remove_items(db, stores, k.id).await?;
        result.removed += 1;
    }
    finish(db, id, "ok", None).await?;
    Ok(result)
}

async fn finish(db: &PgPool, id: Uuid, status: &str, error: Option<&str>) -> Result<ScanResult> {
    // The result of a scan that stopped early: nothing changed.
    sqlx::query(
        "UPDATE storage_imports SET status = $2, last_error = $3, scanned_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(status)
    .bind(error)
    .execute(db)
    .await?;
    Ok(ScanResult::default())
}

/// Find or make the document folders mirroring the storage's sub-folders.
#[derive(Default)]
struct FolderCache(HashMap<(Option<Uuid>, String), Uuid>);

impl FolderCache {
    async fn folder(
        &mut self,
        db: &PgPool,
        household: Uuid,
        owner: Uuid,
        path: &[&str],
    ) -> Result<Option<Uuid>> {
        let mut parent: Option<Uuid> = None;
        for name in path {
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            let k = (parent, name.to_string());
            if let Some(id) = self.0.get(&k) {
                parent = Some(*id);
                continue;
            }
            let existing: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM folders WHERE household_id = $1 AND parent_id IS NOT DISTINCT FROM $2
                   AND name = $3 AND space_id = $4
                 ORDER BY created_at LIMIT 1",
            )
            .bind(household)
            .bind(parent)
            .bind(name)
            .bind(owner)
            .fetch_optional(db)
            .await?;
            let id = match existing {
                Some(id) => id,
                None => {
                    let id = new_id();
                    sqlx::query(
                        "INSERT INTO folders (id, household_id, parent_id, name, space_id)
                         VALUES ($1, $2, $3, $4, $5)",
                    )
                    .bind(id)
                    .bind(household)
                    .bind(parent)
                    .bind(name)
                    .bind(owner)
                    .execute(db)
                    .await?;
                    id
                }
            };
            self.0.insert(k, id);
            parent = Some(id);
        }
        Ok(parent)
    }
}

#[allow(clippy::too_many_arguments)]
async fn add(
    db: &PgPool,
    row: &ImportRow,
    import: Uuid,
    target: ImportTarget,
    key: &str,
    rel: &str,
    entry: &Entry,
    mime: &str,
    folders: &mut FolderCache,
) -> Result<()> {
    let filename = rel.rsplit('/').next().unwrap_or(rel).to_string();
    // Documents keep the folder structure, under a folder named after the imported one.
    let folder = if target == ImportTarget::Documents {
        let mut path: Vec<&str> = row
            .path
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .into_iter()
            .collect();
        let dirs: Vec<&str> = rel.split('/').collect();
        path.extend(&dirs[..dirs.len() - 1]);
        folders
            .folder(db, row.household_id, row.space_id, &path)
            .await?
    } else {
        None
    };

    let mut tx = db.begin().await?;
    let file_id = new_id();
    let inserted = sqlx::query(
        "INSERT INTO files (id, household_id, storage_key, sha256, filename, mime, size_bytes,
                            created_by, space_id, location_id, import_id, source_modified)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         ON CONFLICT (import_id, storage_key) WHERE import_id IS NOT NULL DO NOTHING",
    )
    .bind(file_id)
    .bind(row.household_id)
    .bind(key)
    .bind(marker(entry.meta.size, entry.meta.modified))
    .bind(&filename)
    .bind(mime)
    .bind(entry.meta.size as i64)
    .bind(row.created_by)
    .bind(row.space_id)
    .bind(row.location_id)
    .bind(import)
    .bind(entry.meta.modified)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Ok(()); // another scan added it
    }
    match target {
        ImportTarget::Photos => {
            photos::insert(
                &mut tx,
                row.household_id,
                file_id,
                row.space_id,
                row.created_by,
            )
            .await?;
        }
        ImportTarget::Documents => {
            let doc = new_id();
            sqlx::query(
                "INSERT INTO documents (id, household_id, file_id, folder_id, title, created_by,
                                        space_id)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
            )
            .bind(doc)
            .bind(row.household_id)
            .bind(file_id)
            .bind(folder)
            .bind(title_from_filename(&filename))
            .bind(row.created_by)
            .bind(row.space_id)
            .execute(&mut *tx)
            .await?;
            homy_jobs::enqueue(
                &mut *tx,
                homy_jobs::NewJob::new(INDEX_JOB, json!({ "document_id": doc }))
                    .household(row.household_id),
            )
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Stands in for the content hash, which a scan doesn't read the file to compute.
fn marker(size: u64, modified: Option<i64>) -> String {
    format!("imported:{size}:{}", modified.unwrap_or(0))
}

/// The file changed on the storage: process its photo or document again.
async fn changed(
    db: &PgPool,
    stores: &Stores,
    household: Uuid,
    file: Uuid,
    size: i64,
    modified: Option<i64>,
) -> Result<()> {
    sqlx::query(
        "UPDATE files SET size_bytes = $2, source_modified = $3, sha256 = $4 WHERE id = $1",
    )
    .bind(file)
    .bind(size)
    .bind(modified)
    .bind(marker(size as u64, modified))
    .execute(db)
    .await?;
    // The photo, then the derived files it no longer has.
    type Reset = (Uuid, Option<Uuid>, Option<Uuid>, Option<Uuid>);
    let photos: Vec<Reset> = sqlx::query_as(
        "UPDATE photos p SET status = 'pending', thumb_file_id = NULL, preview_file_id = NULL,
                video_file_id = CASE WHEN p.kind = 'video' THEN NULL ELSE p.video_file_id END,
                taken_at = NULL, thumbhash = NULL
         FROM photos old WHERE old.id = p.id AND p.file_id = $1
         RETURNING p.id, old.thumb_file_id, old.preview_file_id,
                   CASE WHEN old.kind = 'video' THEN old.video_file_id END",
    )
    .bind(file)
    .fetch_all(db)
    .await?;
    for (photo, thumb, preview, copy) in photos {
        for d in [thumb, preview, copy].into_iter().flatten() {
            files::release(db, stores, d).await?;
        }
        homy_jobs::enqueue(
            db,
            homy_jobs::NewJob::new(THUMB_JOB, json!({ "photo_id": photo })).household(household),
        )
        .await?;
    }
    let docs: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE documents SET status = 'pending', content_text = '' WHERE file_id = $1 RETURNING id",
    )
    .bind(file)
    .fetch_all(db)
    .await?;
    for doc in docs {
        homy_jobs::enqueue(
            db,
            homy_jobs::NewJob::new(INDEX_JOB, json!({ "document_id": doc })).household(household),
        )
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use homy_storage::Meta;

    fn e(path: &str, size: u64) -> Entry {
        Entry {
            path: path.into(),
            meta: Meta {
                size,
                modified: Some(1),
            },
        }
    }

    #[test]
    fn paths_are_cleaned() {
        assert_eq!(clean_path(" /photo//2019/ ").unwrap(), "photo/2019");
        assert_eq!(clean_path("").unwrap(), "");
        assert!(clean_path("a/../b").is_err());
    }

    #[test]
    fn scans_keep_what_the_target_takes() {
        let p = ImportTarget::Photos;
        assert!(wanted(&e("photo/a.jpg", 10), p, "Homy").is_some());
        assert!(wanted(&e("photo/a.pdf", 10), p, "Homy").is_none());
        assert!(wanted(&e("photo/@eaDir/a.jpg", 10), p, "Homy").is_none());
        assert!(wanted(&e("photo/.hidden.jpg", 10), p, "Homy").is_none());
        assert!(wanted(&e("photo/empty.jpg", 0), p, "Homy").is_none());
        assert!(wanted(&e("Homy/Photos/a.jpg", 10), p, "Homy").is_none());
        let d = ImportTarget::Documents;
        assert_eq!(
            wanted(&e("scans/tax.pdf", 10), d, "Homy").as_deref(),
            Some("application/pdf")
        );
        assert!(wanted(&e("scans/Thumbs.db", 10), d, "Homy").is_none());
    }
}
