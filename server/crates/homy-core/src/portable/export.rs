//! Build a `.homy` archive: choose the rows, write them and their files to a zip on disk.

use super::tables::{EXTERNAL, Pick, TABLES, Table};
use super::{FORMAT, Manifest, ManifestMember, ManifestSpace, export_path};
use crate::error::{Error, Result};
use crate::spaces::Viewer;
use crate::storage::Stores;
use async_zip::{Compression, ZipEntryBuilder, tokio::write::ZipFileWriter};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

/// Which rows of a space table: `space_id = ANY(spaces)`, and for the `mine` scope only those in
/// the member's own space or created by them.
struct Filter {
    spaces: Vec<Uuid>,
    /// `mine`: (personal space, member).
    own: Option<(Uuid, Uuid)>,
    /// The member's own rows (conversations): not for a former member's space.
    user: Option<Uuid>,
}

/// Run an export job: build the archive and record the outcome. A failure is recorded on the
/// export, not retried.
pub async fn run(db: &PgPool, storage: &Stores, id: Uuid) -> Result<()> {
    let row: Option<(Uuid, Uuid, String, Option<Uuid>)> = sqlx::query_as(
        "UPDATE data_exports SET status = 'running' WHERE id = $1 AND status IN ('queued', 'running')
         RETURNING household_id, user_id, scope, space_id",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some((household_id, user_id, scope, space)) = row else {
        return Ok(());
    };
    let path = export_path(storage, id);
    match build(db, storage, household_id, user_id, &scope, space, &path).await {
        Ok((size, counts)) => {
            sqlx::query(
                "UPDATE data_exports SET status = 'ready', size_bytes = $2, counts = $3,
                    finished_at = now(), expires_at = now() + interval '7 days' WHERE id = $1",
            )
            .bind(id)
            .bind(size)
            .bind(counts)
            .execute(db)
            .await?;
        }
        Err(e) => {
            tracing::warn!(export = %id, error = %e, "export failed");
            let _ = tokio::fs::remove_file(&path).await;
            sqlx::query(
                "UPDATE data_exports SET status = 'failed', error = $2, finished_at = now()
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

/// The job was stopped: what it had written goes.
pub(crate) async fn stopped(db: &PgPool, storage: &Stores, id: Uuid) -> Result<()> {
    let path = export_path(storage, id);
    super::remove(path.with_extension("part")).await?;
    super::remove(path).await?;
    sqlx::query(
        "UPDATE data_exports SET status = 'failed', error = 'Stopped', finished_at = now()
         WHERE id = $1 AND status IN ('queued', 'running')",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

async fn build(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Uuid,
    scope: &str,
    space: Option<Uuid>,
    path: &std::path::Path,
) -> Result<(i64, Value)> {
    let filter = match (scope, space) {
        ("space", Some(s)) => Filter {
            spaces: vec![s],
            own: None,
            user: None,
        },
        ("space", None) => return Err(Error::not_found("space")),
        _ => {
            let v = Viewer::member(db, household_id, Some(user_id)).await?;
            let personal = v
                .personal()
                .ok_or_else(|| Error::Forbidden("not a member of this household".into()))?;
            Filter {
                spaces: v.bind().unwrap_or_default(),
                own: (scope == "mine").then_some((personal, user_id)),
                user: Some(user_id),
            }
        }
    };
    let chosen = choose(db, household_id, &filter).await?;

    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(Error::internal)?;
    }
    let tmp = path.with_extension("part");
    let file = tokio::fs::File::create(&tmp)
        .await
        .map_err(Error::internal)?;
    let mut zip = ZipFileWriter::with_tokio(file);
    let mut counts = BTreeMap::new();
    let mut spaces: HashSet<Uuid> = HashSet::new();
    let mut file_ids: Vec<Uuid> = Vec::new();

    for t in TABLES {
        let rows = dump(db, t, &chosen).await?;
        if rows.is_empty() {
            continue;
        }
        for r in &rows {
            if let Some(s) = uuid_of(r, "space_id") {
                spaces.insert(s);
            }
            for (col, _) in t.files {
                if let Some(f) = uuid_of(r, col) {
                    file_ids.push(f);
                }
            }
        }
        counts.insert(t.name.to_string(), rows.len() as i64);
        write(&mut zip, &format!("data/{}.ndjson", t.name), &ndjson(&rows)).await?;
    }

    let records = external_records(db, household_id, &filter).await?;
    if !records.is_empty() {
        spaces.extend(records.iter().filter_map(|r| uuid_of(r, "space_id")));
        counts.insert(EXTERNAL.into(), records.len() as i64);
        write(
            &mut zip,
            &format!("data/{EXTERNAL}.ndjson"),
            &ndjson(&records),
        )
        .await?;
        // What each app is and what its fields mean, for whoever reads the archive without Homy.
        let apps: HashSet<&str> = records.iter().filter_map(|r| r["app"].as_str()).collect();
        let apps: Vec<Value> = apps
            .into_iter()
            .filter_map(|a| crate::external::packages::get(a).ok())
            .map(|p| json!(p.manifest))
            .collect();
        write(&mut zip, "data/ext_apps.ndjson", &ndjson(&apps)).await?;
    }

    // The files: their rows, then each blob once.
    file_ids.sort();
    file_ids.dedup();
    let files: Vec<Value> = sqlx::query_scalar(
        "SELECT to_jsonb(f) - ARRAY['household_id', 'storage_key', 'location_id', 'identity_id',
                                    'import_id', 'source_modified']
         FROM files f WHERE household_id = $1 AND id = ANY($2)",
    )
    .bind(household_id)
    .bind(&file_ids)
    .fetch_all(db)
    .await?;
    let mut files_bytes = 0i64;
    let mut written: HashSet<String> = HashSet::new();
    let mut kept = Vec::with_capacity(files.len());
    let job = homy_jobs::current();
    let total = files.len() as i64;
    for (i, f) in files.into_iter().enumerate() {
        job.set(i as i64, total);
        let (Some(id), Some(sha)) = (uuid_of(&f, "id"), f["sha256"].as_str()) else {
            continue;
        };
        if let Some(s) = uuid_of(&f, "space_id") {
            spaces.insert(s);
        }
        if written.contains(sha) {
            kept.push(f);
            continue;
        }
        match crate::files::content(db, storage, household_id, id).await {
            Ok(c) => {
                files_bytes += c.bytes.len() as i64;
                let entry =
                    ZipEntryBuilder::new(format!("files/{sha}").into(), Compression::Stored);
                zip.write_entry_whole(entry, &c.bytes)
                    .await
                    .map_err(Error::internal)?;
                written.insert(sha.to_string());
                kept.push(f);
            }
            Err(e) => tracing::warn!(file = %id, error = %e, "export: file left out"),
        }
    }
    if !kept.is_empty() {
        counts.insert("files".into(), kept.len() as i64);
        write(&mut zip, "data/files.ndjson", &ndjson(&kept)).await?;
    }

    let (name, email): (String, String) =
        sqlx::query_as("SELECT name, email FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_one(db)
            .await?;
    let household: String = sqlx::query_scalar("SELECT name FROM households WHERE id = $1")
        .bind(household_id)
        .fetch_one(db)
        .await?;
    let space_ids: Vec<Uuid> = spaces.into_iter().collect();
    let spaces: Vec<(Uuid, String, Option<String>, String)> =
        sqlx::query_as("SELECT id, kind, name, icon FROM spaces WHERE id = ANY($1)")
            .bind(&space_ids)
            .fetch_all(db)
            .await?;
    // For a former member's space, the archive is theirs, not the owner's.
    let member = match space {
        Some(s) => sqlx::query_as::<_, (String, String)>(
            "SELECT u.name, u.email FROM spaces s JOIN users u ON u.id = s.owner_user_id
             WHERE s.id = $1",
        )
        .bind(s)
        .fetch_optional(db)
        .await?
        .unwrap_or((name, email)),
        None => (name, email),
    };
    let manifest = Manifest {
        format: FORMAT,
        exported_at: chrono::Utc::now(),
        member: ManifestMember {
            name: member.0,
            email: member.1,
        },
        household,
        scope: scope.to_string(),
        spaces: spaces
            .into_iter()
            .map(|(id, kind, name, icon)| ManifestSpace {
                id,
                kind,
                name,
                icon: Some(icon),
            })
            .collect(),
        counts: counts.clone(),
        files_bytes,
    };
    let bytes = serde_json::to_vec_pretty(&manifest).map_err(Error::internal)?;
    write(&mut zip, "manifest.json", &bytes).await?;
    zip.close().await.map_err(Error::internal)?;
    tokio::fs::rename(&tmp, path)
        .await
        .map_err(Error::internal)?;
    let size = tokio::fs::metadata(path)
        .await
        .map_err(Error::internal)?
        .len() as i64;
    Ok((size, json!(counts)))
}

/// The ids of the rows of each table with an `id`, and for link tables the ids of their parents.
async fn choose(
    db: &PgPool,
    household_id: Uuid,
    filter: &Filter,
) -> Result<HashMap<&'static str, Vec<Uuid>>> {
    let mut chosen: HashMap<&'static str, Vec<Uuid>> = HashMap::new();
    for t in TABLES {
        let ids = match t.pick {
            Pick::Space => by_space(db, t.name, household_id, filter).await?,
            Pick::Parent(col, parent) => {
                if !t.has_id {
                    continue;
                }
                children(db, t.name, col, chosen.get(parent).map_or(&[][..], |v| v)).await?
            }
            Pick::SpaceOrParent(col, parent) => {
                let own = by_space(db, t.name, household_id, filter).await?;
                // Their parents come along.
                let parents: Vec<Uuid> = sqlx::query_scalar(&format!(
                    "SELECT DISTINCT {col} FROM {} WHERE id = ANY($1) AND {col} IS NOT NULL",
                    t.name
                ))
                .bind(&own)
                .fetch_all(db)
                .await?;
                let list = chosen.entry(parent).or_default();
                list.extend(parents);
                list.sort();
                list.dedup();
                let mut ids = children(db, t.name, col, list).await?;
                ids.extend(own);
                ids.sort();
                ids.dedup();
                ids
            }
            Pick::Mine => match filter.user {
                Some(user) => {
                    sqlx::query_scalar(&format!(
                        "SELECT id FROM {} WHERE household_id = $1 AND user_id = $2",
                        t.name
                    ))
                    .bind(household_id)
                    .bind(user)
                    .fetch_all(db)
                    .await?
                }
                None => vec![],
            },
            Pick::Referenced => continue,
        };
        chosen.insert(t.name, ids);
    }
    // Rows pointing to a referenced table (categories) bring the rows they point to.
    for target in TABLES.iter().filter(|t| matches!(t.pick, Pick::Referenced)) {
        let mut ids = Vec::new();
        for t in TABLES {
            for (col, to) in t.refs {
                if *to != target.name || !t.has_id {
                    continue;
                }
                let found: Vec<Uuid> = sqlx::query_scalar(&format!(
                    "SELECT DISTINCT {col} FROM {} WHERE id = ANY($1) AND {col} IS NOT NULL",
                    t.name
                ))
                .bind(chosen.get(t.name).map_or(&[][..], |v| v))
                .fetch_all(db)
                .await?;
                ids.extend(found);
            }
        }
        ids.sort();
        ids.dedup();
        chosen.insert(target.name, ids);
    }
    Ok(chosen)
}

async fn by_space(
    db: &PgPool,
    table: &str,
    household_id: Uuid,
    filter: &Filter,
) -> Result<Vec<Uuid>> {
    let (personal, user) = filter.own.unzip();
    Ok(sqlx::query_scalar(&format!(
        "SELECT id FROM {table} WHERE household_id = $1 AND space_id = ANY($2)
           AND ($3::uuid IS NULL OR space_id = $3 OR created_by = $4)"
    ))
    .bind(household_id)
    .bind(&filter.spaces)
    .bind(personal)
    .bind(user)
    .fetch_all(db)
    .await?)
}

/// The records of external apps, those that wait for their app included. A record names its app
/// instead of its installation, which means nothing elsewhere.
async fn external_records(db: &PgPool, household_id: Uuid, filter: &Filter) -> Result<Vec<Value>> {
    let (personal, user) = filter.own.unzip();
    let chosen = "r.household_id = $1 AND r.space_id = ANY($2)
        AND ($3::uuid IS NULL OR r.space_id = $3 OR r.created_by = $4)";
    let row = "'space_id', r.space_id, 'collection', r.collection, 'data', r.data,
        'created_at', r.created_at";
    Ok(sqlx::query_scalar(&format!(
        "SELECT jsonb_build_object('app', i.app, {row}) FROM ext_records r
         JOIN ext_installations i ON i.id = r.installation_id WHERE {chosen}
         UNION ALL
         SELECT jsonb_build_object('app', r.app, {row}) FROM ext_waiting r WHERE {chosen}"
    ))
    .bind(household_id)
    .bind(&filter.spaces)
    .bind(personal)
    .bind(user)
    .fetch_all(db)
    .await?)
}

async fn children(db: &PgPool, table: &str, col: &str, parents: &[Uuid]) -> Result<Vec<Uuid>> {
    Ok(
        sqlx::query_scalar(&format!("SELECT id FROM {table} WHERE {col} = ANY($1)"))
            .bind(parents)
            .fetch_all(db)
            .await?,
    )
}

/// The chosen rows of a table as JSON, without the columns that don't travel.
async fn dump(
    db: &PgPool,
    t: &Table,
    chosen: &HashMap<&'static str, Vec<Uuid>>,
) -> Result<Vec<Value>> {
    let mut drop: Vec<&str> = vec!["household_id"];
    drop.extend(t.drop);
    let (col, ids) = match (t.has_id, t.pick) {
        (true, _) => ("id", chosen.get(t.name)),
        (false, Pick::Parent(col, parent)) => (col, chosen.get(parent)),
        _ => return Ok(vec![]),
    };
    let Some(ids) = ids.filter(|v| !v.is_empty()) else {
        return Ok(vec![]);
    };
    Ok(sqlx::query_scalar(&format!(
        "SELECT to_jsonb(x) - $2::text[] FROM {} x WHERE {col} = ANY($1)",
        t.name
    ))
    .bind(ids)
    .bind(&drop)
    .fetch_all(db)
    .await?)
}

pub(crate) fn uuid_of(row: &Value, col: &str) -> Option<Uuid> {
    row.get(col)?.as_str()?.parse().ok()
}

fn ndjson(rows: &[Value]) -> Vec<u8> {
    let mut out = Vec::new();
    for r in rows {
        out.extend(serde_json::to_vec(r).unwrap_or_default());
        out.push(b'\n');
    }
    out
}

async fn write(zip: &mut ZipFileWriter<tokio::fs::File>, name: &str, bytes: &[u8]) -> Result<()> {
    let entry = ZipEntryBuilder::new(name.to_string().into(), Compression::Deflate);
    zip.write_entry_whole(entry, bytes)
        .await
        .map_err(Error::internal)
}
