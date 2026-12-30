//! Read a `.homy` archive into a household: new ids, references kept, files stored again.

use super::tables::{EXTERNAL, Fixed, Pick, TABLES, Table};
use super::{FORMAT, Manifest, import_path};
use crate::error::{Error, Result};
use crate::palette::check_space_icon;
use crate::spaces::{Viewer, select_new};
use crate::storage::Stores;
use async_zip::tokio::read::fs::ZipFileReader;
use serde_json::{Map, Value, json};
use sqlx::{Acquire, PgPool};
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

/// What an import did, per table.
#[derive(Debug, Default)]
struct Summary {
    imported: BTreeMap<String, i64>,
    skipped: BTreeMap<String, BTreeMap<String, i64>>,
    /// Records of external apps that wait until the owner adds their app.
    waiting: i64,
}

impl Summary {
    fn add(&mut self, table: &str) {
        *self.imported.entry(table.to_string()).or_default() += 1;
    }
    fn add_many(&mut self, table: &str, n: i64) {
        if n > 0 {
            *self.imported.entry(table.into()).or_default() += n;
        }
    }
    fn skip_many(&mut self, table: &str, why: &str, n: i64) {
        for _ in 0..n {
            self.skip(table, why);
        }
    }
    fn skip(&mut self, table: &str, why: impl Into<String>) {
        *self
            .skipped
            .entry(table.to_string())
            .or_default()
            .entry(why.into())
            .or_default() += 1;
    }
    fn json(&self) -> Value {
        json!({ "imported": self.imported, "skipped": self.skipped, "waiting": self.waiting })
    }
}

/// Run an import job and record the outcome. A failure is recorded on the import, not retried.
pub async fn run(db: &PgPool, storage: &Stores, id: Uuid) -> Result<()> {
    let row: Option<(Uuid, Uuid, String)> = sqlx::query_as(
        "UPDATE data_imports SET status = 'running' WHERE id = $1 AND status IN ('queued', 'running')
         RETURNING household_id, user_id, target",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some((household_id, user_id, target)) = row else {
        return Ok(());
    };
    let path = import_path(storage, id);
    let outcome = apply(db, storage, household_id, user_id, &target, &path).await;
    let _ = tokio::fs::remove_file(&path).await;
    match outcome {
        Ok(summary) => {
            sqlx::query(
                "UPDATE data_imports SET status = 'done', summary = $2, finished_at = now()
                 WHERE id = $1",
            )
            .bind(id)
            .bind(summary)
            .execute(db)
            .await?;
        }
        Err(e) => {
            tracing::warn!(import = %id, error = %e, "import failed");
            sqlx::query(
                "UPDATE data_imports SET status = 'failed', error = $2, finished_at = now()
                 WHERE id = $1",
            )
            .bind(id)
            .bind(e.to_string())
            .execute(db)
            .await?;
        }
    }
    Ok(())
}

/// The job was stopped before it ran: nothing was imported, and the archive goes.
pub(crate) async fn stopped(db: &PgPool, storage: &Stores, id: Uuid) -> Result<()> {
    super::remove(import_path(storage, id)).await?;
    sqlx::query(
        "UPDATE data_imports SET status = 'failed', error = 'Stopped', finished_at = now()
         WHERE id = $1 AND status = 'queued'",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

fn bad_archive<E: std::fmt::Display>(e: E) -> Error {
    Error::validation(format!("this isn't a Homy archive that can be read ({e})"))
}

struct Archive {
    zip: ZipFileReader,
    names: HashMap<String, usize>,
}

impl Archive {
    async fn open(path: &std::path::Path) -> Result<Self> {
        let zip = ZipFileReader::new(path).await.map_err(bad_archive)?;
        let names = zip
            .file()
            .entries()
            .iter()
            .enumerate()
            .filter_map(|(i, e)| e.filename().as_str().ok().map(|n| (n.to_string(), i)))
            .collect();
        Ok(Self { zip, names })
    }

    async fn read(&self, name: &str) -> Result<Option<Vec<u8>>> {
        let Some(&i) = self.names.get(name) else {
            return Ok(None);
        };
        let mut reader = self.zip.reader_with_entry(i).await.map_err(bad_archive)?;
        let mut buf = Vec::new();
        reader
            .read_to_end_checked(&mut buf)
            .await
            .map_err(bad_archive)?;
        Ok(Some(buf))
    }

    async fn rows(&self, table: &str) -> Result<Vec<Map<String, Value>>> {
        let Some(bytes) = self.read(&format!("data/{table}.ndjson")).await? else {
            return Ok(vec![]);
        };
        bytes
            .split(|b| *b == b'\n')
            .filter(|l| !l.is_empty())
            .map(|l| serde_json::from_slice::<Map<String, Value>>(l).map_err(bad_archive))
            .collect()
    }
}

async fn apply(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Uuid,
    target: &str,
    path: &std::path::Path,
) -> Result<Value> {
    let archive = Archive::open(path).await?;
    let manifest: Manifest = serde_json::from_slice(
        &archive
            .read("manifest.json")
            .await?
            .ok_or_else(|| bad_archive("no manifest"))?,
    )
    .map_err(bad_archive)?;
    if manifest.format > FORMAT {
        return Err(Error::validation(
            "this archive was made by a newer Homy: update this server first",
        ));
    }
    let family = crate::spaces::family_of(db, household_id).await?;
    let personal = crate::spaces::personal_of(db, household_id, user_id).await?;
    let into = if target == "family" { family } else { personal };
    let kinds: HashMap<Uuid, (&str, Option<&str>)> = manifest
        .spaces
        .iter()
        .map(|s| (s.id, (s.kind.as_str(), s.name.as_deref())))
        .collect();

    let files = archive.rows("files").await?;
    let mut data: HashMap<&str, Vec<Map<String, Value>>> = HashMap::new();
    for t in TABLES {
        data.insert(t.name, archive.rows(t.name).await?);
    }
    data.insert(EXTERNAL, archive.rows(EXTERNAL).await?);

    // Thumbnails and previews are stored outside the quota.
    let mut derived: HashSet<Uuid> = HashSet::new();
    let mut counted: HashSet<Uuid> = HashSet::new();
    for t in TABLES {
        for row in &data[t.name] {
            for (col, is_derived) in t.files {
                if let Some(f) = row.get(*col).and_then(|v| v.as_str()?.parse().ok()) {
                    if *is_derived {
                        derived.insert(f);
                    } else {
                        counted.insert(f);
                    }
                }
            }
        }
    }
    derived.retain(|f| !counted.contains(f));

    // Refuse before writing anything when the files don't fit.
    let shared = |s: Option<Uuid>| {
        s.and_then(|s| kinds.get(&s))
            .is_some_and(|k| k.0 == "shared")
    };
    let into_bucket = crate::spaces::quota_bucket(db, into, Some(user_id)).await?;
    let mut need: HashMap<Option<Uuid>, i64> = HashMap::new();
    for f in &files {
        let Some(id) = f.get("id").and_then(|v| v.as_str()?.parse::<Uuid>().ok()) else {
            continue;
        };
        if derived.contains(&id) {
            continue;
        }
        let space = f.get("space_id").and_then(|v| v.as_str()?.parse().ok());
        let bucket = if shared(space) {
            Some(user_id)
        } else {
            into_bucket
        };
        *need.entry(bucket).or_default() +=
            f.get("size_bytes").and_then(Value::as_i64).unwrap_or(0);
    }
    for (bucket, bytes) in &need {
        if let Some(limit) = crate::files::space_quota(db, household_id, *bucket).await? {
            let used = crate::files::space_used(db, household_id, *bucket).await?;
            if used + bytes > limit {
                return Err(Error::validation(format!(
                    "the archive's files ({}) don't fit: {} of storage is left",
                    crate::files::human_size(*bytes),
                    crate::files::human_size((limit - used).max(0)),
                )));
            }
        }
    }

    // Shared spaces of the archive become shared spaces of the importer.
    let mut spaces: HashMap<Uuid, Uuid> = HashMap::new();
    let mut created_spaces = Vec::new();
    for s in &manifest.spaces {
        let to = if s.kind == "shared" {
            let id = crate::new_id();
            let name = s
                .name
                .clone()
                .unwrap_or_else(|| manifest.member.name.clone());
            // An icon this server doesn't know is dropped: the space gets a free one.
            let icon = s.icon.as_deref().and_then(|i| check_space_icon(i).ok());
            let viewer = Viewer::member(db, household_id, Some(user_id)).await?;
            let mut tx = db.begin().await?;
            sqlx::query(
                "INSERT INTO spaces (id, household_id, kind, name, created_by, icon)
                 VALUES ($1, $2, 'shared', $3, $4, $5)",
            )
            .bind(id)
            .bind(household_id)
            .bind(&name)
            .bind(user_id)
            .bind(icon)
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "INSERT INTO space_members (space_id, user_id, role, added_by)
                 VALUES ($1, $2, 'edit', $2)",
            )
            .bind(id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
            select_new(&mut tx, &viewer, id).await?;
            tx.commit().await?;
            created_spaces.push(id);
            id
        } else {
            into
        };
        spaces.insert(s.id, to);
    }
    let space_for = |old: Option<Uuid>| old.and_then(|o| spaces.get(&o).copied()).unwrap_or(into);

    let mut summary = Summary::default();
    let mut ids: HashMap<Uuid, Uuid> = HashMap::new();
    let mut stored = Vec::new();
    let outcome = async {
        // Files first: they live outside the rows' transaction.
        let job = homy_jobs::current();
        for (i, f) in files.iter().enumerate() {
            job.set(i as i64, files.len() as i64);
            let (Some(old), Some(sha)) = (
                f.get("id").and_then(|v| v.as_str()?.parse::<Uuid>().ok()),
                f.get("sha256").and_then(Value::as_str),
            ) else {
                continue;
            };
            let Some(bytes) = archive.read(&format!("files/{sha}")).await? else {
                summary.skip("files", "missing from the archive");
                continue;
            };
            let name = f.get("filename").and_then(Value::as_str).unwrap_or("file");
            let mime = f.get("mime").and_then(Value::as_str);
            let space = space_for(f.get("space_id").and_then(|v| v.as_str()?.parse().ok()));
            let new = if derived.contains(&old) {
                crate::files::store_derived(
                    db,
                    storage,
                    household_id,
                    space,
                    name,
                    mime.unwrap_or("application/octet-stream"),
                    bytes.into(),
                )
                .await?
            } else {
                crate::files::store(
                    db,
                    storage,
                    household_id,
                    Some(user_id),
                    space,
                    name,
                    mime,
                    bytes.into(),
                )
                .await?
            };
            stored.push(new);
            ids.insert(old, new);
            summary.add("files");
        }
        insert_rows(
            db,
            household_id,
            user_id,
            &space_for,
            &data,
            &mut ids,
            &mut summary,
        )
        .await
    }
    .await;

    if let Err(e) = outcome {
        for f in stored {
            let _ = crate::files::release(db, storage, f).await;
        }
        for s in created_spaces {
            let _ = sqlx::query("DELETE FROM spaces WHERE id = $1")
                .bind(s)
                .execute(db)
                .await;
        }
        return Err(e);
    }

    // The records of external apps wait for their app, or go straight to the one that is there.
    let mut apps: HashMap<&str, i64> = HashMap::new();
    for app in data[EXTERNAL].iter().filter_map(|r| r.get("app")?.as_str()) {
        *apps.entry(app).or_default() += 1;
    }
    for (app, n) in apps {
        // An app that this server doesn't know can't be installed yet: its records wait too.
        let (came, refused) = match crate::external::packages::get(app) {
            Ok(_) => crate::external::records::receive(db, household_id, app).await?,
            Err(_) => (0, 0),
        };
        summary.add_many(EXTERNAL, came);
        summary.skip_many(EXTERNAL, "don't fit the app", refused);
        if came + refused == 0 {
            summary.waiting += n;
        }
    }

    // Index documents and analyse photos again, as on upload.
    for (table, old) in [
        ("documents", &data["documents"]),
        ("photos", &data["photos"]),
    ] {
        for row in old {
            let Some(new) = row
                .get("id")
                .and_then(|v| v.as_str()?.parse::<Uuid>().ok())
                .and_then(|o| ids.get(&o).copied())
            else {
                continue;
            };
            if table == "documents" {
                homy_jobs::enqueue(
                    db,
                    homy_jobs::NewJob::new(
                        crate::apps::documents::INDEX_JOB,
                        json!({ "document_id": new, "reindex": true }),
                    )
                    .household(household_id),
                )
                .await?;
            } else {
                crate::apps::photos::analysis::enqueue(db, household_id, new).await?;
            }
        }
    }
    Ok(summary.json())
}

/// The columns rows may set, and which of them are required.
async fn columns(db: &PgPool, table: &str) -> Result<HashMap<String, bool>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT column_name::text, is_nullable::text FROM information_schema.columns
         WHERE table_schema = current_schema() AND table_name = $1 AND is_generated = 'NEVER'",
    )
    .bind(table)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(c, n)| (c, n == "NO")).collect())
}

async fn insert_rows(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    space_for: &(dyn Fn(Option<Uuid>) -> Uuid + Sync),
    data: &HashMap<&str, Vec<Map<String, Value>>>,
    ids: &mut HashMap<Uuid, Uuid>,
    summary: &mut Summary,
) -> Result<()> {
    // Every row gets its new id up front, so references in any order resolve.
    for t in TABLES.iter().filter(|t| t.has_id) {
        for row in &data[t.name] {
            if let Some(old) = row.get("id").and_then(|v| v.as_str()?.parse::<Uuid>().ok()) {
                ids.entry(old).or_insert_with(crate::new_id);
            }
        }
    }
    let mut tx = db.begin().await?;
    for t in TABLES {
        let rows = &data[t.name];
        if rows.is_empty() {
            continue;
        }
        let cols = columns(db, t.name).await?;
        for row in parents_first(t, rows) {
            if matches!(t.pick, Pick::Referenced) {
                // Categories: the household's own one of that name, or a new one.
                let name = row.get("name").and_then(Value::as_str).unwrap_or_default();
                let found: Option<Uuid> = sqlx::query_scalar(
                    "SELECT id FROM categories WHERE household_id = $1 AND lower(name) = lower($2)",
                )
                .bind(household_id)
                .bind(name)
                .fetch_optional(&mut *tx)
                .await?;
                if let (Some(found), Some(old)) = (found, uuid_of_map(row, "id")) {
                    ids.insert(old, found);
                    continue;
                }
            }
            let Some(obj) = rewrite(
                t,
                row,
                &cols,
                household_id,
                user_id,
                space_for,
                ids,
                summary,
            ) else {
                continue;
            };
            let keys: Vec<String> = obj.keys().map(|k| format!("\"{k}\"")).collect();
            let list = keys.join(", ");
            let mut sp = tx.begin().await?;
            let done = sqlx::query(&format!(
                "INSERT INTO {} ({list}) SELECT {list} FROM jsonb_populate_record(NULL::{}, $1)",
                t.name, t.name
            ))
            .bind(Value::Object(obj))
            .execute(&mut *sp)
            .await;
            match done {
                Ok(_) => {
                    sp.commit().await?;
                    summary.add(t.name);
                }
                Err(e) => {
                    tracing::debug!(table = t.name, error = %e, "import: row refused");
                    sp.rollback().await?;
                    summary.skip(t.name, "refused by the database");
                }
            }
        }
    }
    for row in &data[EXTERNAL] {
        let text = |k: &str| row.get(k).and_then(Value::as_str);
        let (Some(app), Some(collection), Some(record)) =
            (text("app"), text("collection"), row.get("data"))
        else {
            summary.skip(EXTERNAL, "unreadable");
            continue;
        };
        let made = text("created_at").and_then(|t| t.parse::<chrono::DateTime<chrono::Utc>>().ok());
        sqlx::query(
            "INSERT INTO ext_waiting (id, household_id, app, space_id, collection, data, created_by,
                                      created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, coalesce($8, now()))",
        )
        .bind(crate::new_id())
        .bind(household_id)
        .bind(app)
        .bind(space_for(uuid_of_map(row, "space_id")))
        .bind(collection)
        .bind(record)
        .bind(user_id)
        .bind(made)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

fn uuid_of_map(row: &Map<String, Value>, col: &str) -> Option<Uuid> {
    row.get(col)?.as_str()?.parse().ok()
}

/// A row ready to insert, or `None` (counted as skipped) when a required reference is missing.
#[allow(clippy::too_many_arguments)]
fn rewrite(
    t: &Table,
    row: &Map<String, Value>,
    cols: &HashMap<String, bool>,
    household_id: Uuid,
    user_id: Uuid,
    space_for: &(dyn Fn(Option<Uuid>) -> Uuid + Sync),
    ids: &HashMap<Uuid, Uuid>,
    summary: &mut Summary,
) -> Option<Map<String, Value>> {
    let mut obj = Map::new();
    for (k, v) in row {
        if cols.contains_key(k) && !t.drop.contains(&k.as_str()) && k != "household_id" {
            obj.insert(k.clone(), v.clone());
        }
    }
    obj.insert("household_id".into(), json!(household_id));
    if t.has_id {
        let new = ids.get(&uuid_of_map(row, "id")?)?;
        obj.insert("id".into(), json!(new));
    }
    if cols.contains_key("space_id") {
        obj.insert(
            "space_id".into(),
            json!(space_for(uuid_of_map(row, "space_id"))),
        );
    }
    for (col, to) in t.refs {
        if !cols.contains_key(*col) {
            continue;
        }
        let Some(old) = uuid_of_map(row, col) else {
            continue;
        };
        match ids.get(&old) {
            Some(new) => {
                obj.insert(col.to_string(), json!(new));
            }
            None if cols[*col] => {
                summary.skip(
                    t.name,
                    format!("its {} isn't in the archive", to.trim_end_matches('s')),
                );
                return None;
            }
            None => {
                obj.insert(col.to_string(), Value::Null);
            }
        }
    }
    for col in t.users {
        if cols.contains_key(*col) && (cols[*col] || row.get(*col).is_some_and(|v| !v.is_null())) {
            obj.insert(col.to_string(), json!(user_id));
        }
    }
    for (col, v) in t.set {
        if cols.contains_key(*col) {
            obj.insert(
                col.to_string(),
                match v {
                    Fixed::Bool(b) => json!(b),
                    Fixed::Text(s) => json!(s),
                },
            );
        }
    }
    Some(obj)
}

/// Rows of a table pointing to themselves (folders, albums, recurring events) in an order where
/// each comes after its parent.
fn parents_first<'a>(t: &Table, rows: &'a [Map<String, Value>]) -> Vec<&'a Map<String, Value>> {
    let Some((col, _)) = t.refs.iter().find(|(_, to)| *to == t.name) else {
        return rows.iter().collect();
    };
    let present: HashSet<Uuid> = rows.iter().filter_map(|r| uuid_of_map(r, "id")).collect();
    let mut placed: HashSet<Uuid> = HashSet::new();
    let mut out = Vec::with_capacity(rows.len());
    let mut left: Vec<&Map<String, Value>> = rows.iter().collect();
    while !left.is_empty() {
        let before = left.len();
        left.retain(|r| {
            let ready = match uuid_of_map(r, col) {
                Some(p) => !present.contains(&p) || placed.contains(&p),
                None => true,
            };
            if ready {
                if let Some(id) = uuid_of_map(r, "id") {
                    placed.insert(id);
                }
                out.push(*r);
            }
            !ready
        });
        if left.len() == before {
            // A cycle: insert the rest as they come.
            out.append(&mut left);
        }
    }
    out
}
