//! Household documents: blobs, folders, tags, indexing and hybrid search.

pub mod chunks;
pub mod entries;
pub mod filing;
pub mod meaning;
pub mod scans;
pub mod settings;
pub mod text_layers;
pub mod tools;
pub mod translations;

use crate::ai::{self, AiDefaults};
use crate::error::{Error, Result};
use crate::files::{self, FileContent};
use crate::files_find::fold_sql;
use crate::models::Models;
use crate::new_id;
use crate::reader::{self, Extraction, MIN_TEXT, Options, Reader};
use crate::spaces::{self, Scope, Space, SpaceFilter, Viewer};
use crate::storage::Stores;
use bytes::Bytes;
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::json;
use sqlx::types::Json;
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

/// Job kind that extracts text, suggests metadata and embeds a document.
pub const INDEX_JOB: &str = "document.index";

/// Document kinds the app knows how to label.
pub const KINDS: &[&str] = &[
    "contract",
    "invoice",
    "receipt",
    "statement",
    "tax",
    "insurance",
    "id",
    "certificate",
    "medical",
    "warranty",
    "manual",
    "letter",
    "payslip",
    "prescription",
    "vehicle",
    "school",
    "travel",
    "recipe",
    "other",
];

/// Another document with the same file.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct DuplicateOf {
    pub id: Uuid,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Document {
    pub id: Uuid,
    pub folder_id: Option<Uuid>,
    pub title: String,
    pub kind: String,
    pub doc_date: Option<NaiveDate>,
    pub notes: String,
    pub tags: Vec<String>,
    /// `pending`, `indexed` or `failed`.
    pub status: String,
    pub filename: String,
    pub mime: String,
    pub size_bytes: i64,
    /// Its current file: what a change to it names as its base.
    pub file_id: Uuid,
    /// In a folder Homy only reads: its file can't be changed, only copied.
    pub imported: bool,
    /// The member whose own space holds it; `None` for the Family space.
    pub space_id: Uuid,
    /// Waiting for a guardian to share it with the Family.
    pub awaiting_approval: bool,
    /// Put in its folder by the household's rules (the move can be undone).
    pub auto_filed: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// After an upload: the document that already holds the same file, when the household asks
    /// to be told.
    #[sqlx(skip)]
    pub duplicate_of: Option<DuplicateOf>,
    /// With a search: the passage that matched best.
    #[sqlx(skip)]
    pub snippet: Option<String>,
    /// With a search: the page of that passage, when the file has pages.
    #[sqlx(skip)]
    pub page: Option<i32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentDetail {
    #[serde(flatten)]
    pub document: Document,
    /// Extracted text (first 20 000 characters).
    pub content_text: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentPage {
    pub items: Vec<Document>,
    pub total: i64,
}

#[derive(Debug, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DocumentQuery {
    /// Search words (full-text, title similarity and, with embeddings, meaning).
    pub q: Option<String>,
    pub folder_id: Option<Uuid>,
    /// A tag, or several separated by commas: only documents that have all of them.
    pub tag: Option<String>,
    pub kind: Option<String>,
    /// `all` (default), `mine` or `family`.
    #[param(inline)]
    pub space: Option<SpaceFilter>,
    /// Without search words: `date` (default), `added` or `title`.
    #[param(inline)]
    pub sort: Option<settings::DocumentSort>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Default)]
pub struct NewDocument {
    pub filename: String,
    pub mime: Option<String>,
    pub bytes: Bytes,
    pub title: Option<String>,
    pub folder_id: Option<Uuid>,
    pub tags: Vec<String>,
    pub kind: Option<String>,
    /// Defaults to the member's preference.
    pub space: Option<Space>,
}

/// Deserialize a field that distinguishes "absent" (outer `None`) from `null` (`Some(None)`).
fn double_option<'de, T, D>(d: D) -> std::result::Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// Partial update; `null` clears `folder_id` / `doc_date`.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateDocument {
    pub title: Option<String>,
    pub kind: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<NaiveDate>)]
    pub doc_date: Option<Option<NaiveDate>>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<Uuid>)]
    pub folder_id: Option<Option<Uuid>>,
    /// Move it to the member's own space or to the Family's.
    pub space: Option<Space>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Folder {
    pub id: Uuid,
    pub parent_id: Option<Uuid>,
    pub name: String,
    /// Documents in it that the member can see.
    pub document_count: i64,
    pub space_id: Uuid,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewFolder {
    pub name: String,
    pub parent_id: Option<Uuid>,
    /// Defaults to the parent folder's space; at the top, to where the member's new items go.
    pub space: Option<Space>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateFolder {
    pub name: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<Uuid>)]
    pub parent_id: Option<Option<Uuid>>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct TagCount {
    pub tag: String,
    pub count: i64,
}

const SELECT: &str = "SELECT d.id, d.folder_id, d.title, d.kind, d.doc_date, d.notes, d.tags, \
     d.status, f.filename, f.mime, f.size_bytes, d.file_id, \
     f.import_id IS NOT NULL AS imported, d.space_id, \
     (d.family_requested_at IS NOT NULL) AS awaiting_approval, d.auto_filed, d.created_at, \
     d.updated_at \
     FROM documents d JOIN files f ON f.id = d.file_id";

/// Trim, lowercase, dedupe; at most 20 tags of 40 characters.
pub fn normalize_tags(tags: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in tags {
        let t: String = t
            .trim()
            .trim_start_matches('#')
            .to_lowercase()
            .chars()
            .take(40)
            .collect();
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    out.truncate(20);
    out
}

fn check_kind(kind: &str) -> Result<()> {
    if KINDS.contains(&kind) {
        Ok(())
    } else {
        Err(Error::validation(format!("unknown kind {kind}")))
    }
}

pub(crate) fn title_from_filename(filename: &str) -> String {
    let stem = match filename.rsplit_once('.') {
        Some((s, _)) if !s.is_empty() => s,
        _ => filename,
    };
    let t = stem.replace(['_', '-'], " ");
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() { "Untitled".into() } else { t }
}

async fn check_folder(db: &PgPool, v: &Viewer, folder_id: Option<Uuid>) -> Result<()> {
    if let Some(id) = folder_id
        && spaces::visible_space(db, v, "folders", id).await.is_err()
    {
        return Err(Error::validation("folder does not exist"));
    }
    Ok(())
}

/// Where a new document goes when no space is named: with the folder it is added to, when the
/// member can add there, else where their new items go.
pub(crate) async fn folder_space(
    db: &PgPool,
    v: &Viewer,
    folder_id: Option<Uuid>,
) -> Result<Space> {
    if let Some(id) = folder_id {
        let space = spaces::visible_space(db, v, "folders", id).await?;
        if v.can_edit(space) {
            return Ok(Space::Id(space));
        }
    }
    v.new_item_space(db).await
}

/// Store a file and create its document; enqueues indexing.
pub async fn upload(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    input: NewDocument,
) -> Result<Document> {
    let (household_id, user_id) = (v.household_id, v.user_id);
    let filename = files::clean_filename(&input.filename);
    let kind = input.kind.unwrap_or_else(|| "other".into());
    check_kind(&kind)?;
    check_folder(db, v, input.folder_id).await?;
    let space = match input.space {
        Some(s) => s,
        None => folder_space(db, v, input.folder_id).await?,
    };
    let (owner, awaiting) = spaces::place(db, v, space).await?;
    let file_id = files::store(
        db,
        storage,
        household_id,
        user_id,
        owner,
        &filename,
        input.mime.as_deref(),
        input.bytes,
    )
    .await?;
    let title = input
        .title
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| title_from_filename(&filename));
    let doc_id = new_id();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO documents (id, household_id, file_id, folder_id, title, kind, tags, created_by,
                                space_id, folder_set_by_member, tags_set_by_member)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $4 IS NOT NULL, cardinality($7) > 0)",
    )
    .bind(doc_id)
    .bind(household_id)
    .bind(file_id)
    .bind(input.folder_id)
    .bind(&title)
    .bind(&kind)
    .bind(normalize_tags(input.tags))
    .bind(user_id)
    .bind(owner)
    .execute(&mut *tx)
    .await?;
    homy_jobs::enqueue(
        &mut *tx,
        homy_jobs::NewJob::new(INDEX_JOB, json!({ "document_id": doc_id })).household(household_id),
    )
    .await?;
    tx.commit().await?;
    spaces::set_awaiting(db, "documents", doc_id, awaiting).await?;
    let mut doc = get_document(db, v, doc_id).await?;
    if settings::get(db, household_id).await?.warn_duplicates {
        doc.duplicate_of = duplicate_of(db, v, doc_id).await?;
    }
    Ok(doc)
}

/// Another document the member can see with the same bytes.
async fn duplicate_of(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Option<DuplicateOf>> {
    Ok(sqlx::query_as(&format!(
        "SELECT o.id, o.title FROM documents d
         JOIN files f ON f.id = d.file_id
         JOIN files g ON g.household_id = f.household_id AND g.sha256 = f.sha256
         JOIN documents o ON o.file_id = g.id AND o.id <> d.id
         WHERE d.id = $1 AND d.household_id = $2 AND {}
         ORDER BY o.created_at LIMIT 1",
        Viewer::sql("o.space_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?)
}

pub async fn get_document(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Document> {
    sqlx::query_as::<_, Document>(&format!(
        "{SELECT} WHERE d.id = $1 AND d.household_id = $2 AND {}",
        Viewer::sql("d.space_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("document"))
}

pub async fn get_detail(db: &PgPool, v: &Viewer, id: Uuid) -> Result<DocumentDetail> {
    let document = get_document(db, v, id).await?;
    let (content_text,): (String,) =
        sqlx::query_as("SELECT left(content_text, 20000) FROM documents WHERE id = $1")
            .bind(id)
            .fetch_one(db)
            .await?;
    Ok(DocumentDetail {
        document,
        content_text,
    })
}

pub async fn update(db: &PgPool, v: &Viewer, id: Uuid, input: UpdateDocument) -> Result<Document> {
    let household_id = v.household_id;
    get_document(db, v, id).await?;
    if let Some(k) = &input.kind {
        check_kind(k)?;
    }
    if let Some(Some(f)) = input.folder_id {
        check_folder(db, v, Some(f)).await?;
    }
    if let Some(space) = input.space {
        spaces::move_item(db, v, "documents", id, space).await?;
    }
    let title = match input.title.map(|t| t.trim().to_string()) {
        Some(t) if t.is_empty() => return Err(Error::validation("title is required")),
        t => t,
    };
    let moved = title.is_some() || input.folder_id.is_some();
    sqlx::query(
        "UPDATE documents SET
            title = coalesce($3, title),
            kind = coalesce($4, kind),
            doc_date = CASE WHEN $5 THEN $6 ELSE doc_date END,
            notes = coalesce($7, notes),
            tags = coalesce($8, tags),
            tags_set_by_member = tags_set_by_member OR $8 IS NOT NULL,
            folder_id = CASE WHEN $9 THEN $10 ELSE folder_id END,
            folder_set_by_member = folder_set_by_member OR $9,
            auto_filed = auto_filed AND NOT $9
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .bind(title)
    .bind(input.kind)
    .bind(input.doc_date.is_some())
    .bind(input.doc_date.flatten())
    .bind(input.notes)
    .bind(input.tags.map(normalize_tags))
    .bind(input.folder_id.is_some())
    .bind(input.folder_id.flatten())
    .execute(db)
    .await?;
    if moved {
        crate::storage::place::relayout_item(db, household_id, "documents", id).await?;
    }
    get_document(db, v, id).await
}

/// Delete a document, then its file row and blob when nothing else uses them.
pub async fn delete(db: &PgPool, storage: &Stores, v: &Viewer, id: Uuid) -> Result<()> {
    spaces::editable_space(db, v, "documents", id).await?;
    let row: Option<(Uuid,)> = sqlx::query_as(
        "DELETE FROM documents WHERE id = $1 AND household_id = $2 RETURNING file_id",
    )
    .bind(id)
    .bind(v.household_id)
    .fetch_optional(db)
    .await?;
    let (file_id,) = row.ok_or_else(|| Error::not_found("document"))?;
    files::release(db, storage, file_id).await
}

pub async fn file(db: &PgPool, storage: &Stores, v: &Viewer, id: Uuid) -> Result<FileContent> {
    spaces::visible_space(db, v, "documents", id).await?;
    let (file_id,): (Uuid,) =
        sqlx::query_as("SELECT file_id FROM documents WHERE id = $1 AND household_id = $2")
            .bind(id)
            .bind(v.household_id)
            .fetch_one(db)
            .await?;
    files::content(db, storage, v.household_id, file_id).await
}

/// `bail 2024` → `bail:* & 2024:*` (safe: only letters and digits survive).
fn prefix_tsquery(q: &str) -> Option<String> {
    let words: Vec<String> = q
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(8)
        .map(|w| format!("{}:*", w.to_lowercase()))
        .collect();
    (!words.is_empty()).then(|| words.join(" & "))
}

/// Household, folder, tags and kind ($1–$4), and the scope at `$n` and `$n+1`. `$3` is one tag (which
/// may hold a comma itself) or several separated by commas.
fn filters(n: usize) -> String {
    format!(
        "d.household_id = $1
         AND ($2::uuid IS NULL OR d.folder_id = $2)
         AND ($3::text IS NULL OR $3 = ANY(d.tags)
              OR d.tags @> array_remove(regexp_split_to_array($3, '\\s*,\\s*'), ''))
         AND ($4::text IS NULL OR d.kind = $4)
         AND {}",
        Scope::sql("d.space_id", n)
    )
}

/// Reciprocal rank fusion of several ranked id lists.
pub fn rrf(lists: &[Vec<Uuid>], k: f64) -> Vec<Uuid> {
    let mut score: HashMap<Uuid, f64> = HashMap::new();
    let mut first_seen: Vec<Uuid> = Vec::new();
    for list in lists {
        for (rank, id) in list.iter().enumerate() {
            let e = score.entry(*id).or_insert_with(|| {
                first_seen.push(*id);
                0.0
            });
            *e += 1.0 / (k + rank as f64 + 1.0);
        }
    }
    first_seen.sort_by(|a, b| score[b].total_cmp(&score[a]));
    first_seen
}

pub async fn list(
    db: &PgPool,
    v: &Viewer,
    query: DocumentQuery,
    defaults: &AiDefaults,
    models: &Models,
) -> Result<DocumentPage> {
    let household_id = v.household_id;
    let scope = v.scope(query.space);
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let offset = query.offset.unwrap_or(0).max(0);
    let tag = query
        .tag
        .map(|t| t.trim().to_lowercase())
        .filter(|t| !t.is_empty());
    let kind = query.kind.filter(|k| !k.is_empty());
    let q = query
        .q
        .map(|q| q.trim().to_string())
        .filter(|q| !q.is_empty());

    let Some(q) = q else {
        let order = match query.sort.unwrap_or_default() {
            settings::DocumentSort::Date => {
                "coalesce(d.doc_date, d.created_at::date) DESC, d.created_at DESC"
            }
            settings::DocumentSort::Added => "d.created_at DESC",
            settings::DocumentSort::Title => "lower(d.title), d.created_at DESC",
        };
        let items = sqlx::query_as::<_, Document>(&format!(
            "{SELECT} WHERE {}
             ORDER BY {order}
             LIMIT $5 OFFSET $6",
            filters(7)
        ))
        .bind(household_id)
        .bind(query.folder_id)
        .bind(&tag)
        .bind(&kind)
        .bind(limit)
        .bind(offset)
        .bind(scope.family)
        .bind(&scope.owners)
        .fetch_all(db)
        .await?;
        let (total,): (i64,) = sqlx::query_as(&format!(
            "SELECT count(*) FROM documents d WHERE {}",
            filters(5)
        ))
        .bind(household_id)
        .bind(query.folder_id)
        .bind(&tag)
        .bind(&kind)
        .bind(scope.family)
        .bind(&scope.owners)
        .fetch_one(db)
        .await?;
        return Ok(DocumentPage { items, total });
    };

    let tsq = prefix_tsquery(&q);
    let text: Vec<(Uuid,)> = sqlx::query_as(&format!(
        "SELECT d.id FROM documents d
         WHERE {} AND (
            ($6::text IS NOT NULL AND d.search @@ to_tsquery('simple', $6))
            OR d.title % $5 OR {} LIKE '%' || {} || '%'
         )
         ORDER BY coalesce(ts_rank(d.search, to_tsquery('simple', coalesce($6, ''))), 0)
                  + similarity(d.title, $5) DESC
         LIMIT 50",
        filters(7),
        fold_sql("d.title"),
        fold_sql("$5"),
    ))
    .bind(household_id)
    .bind(query.folder_id)
    .bind(&tag)
    .bind(&kind)
    .bind(&q)
    .bind(&tsq)
    .bind(scope.family)
    .bind(&scope.owners)
    .fetch_all(db)
    .await?;
    let mut lists = vec![text.into_iter().map(|(id,)| id).collect::<Vec<_>>()];

    let mut query_vector = None;
    if let Some(embedder) = ai::embedder(db, household_id, defaults, models).await? {
        match embedder.query(&q).await {
            Ok(Some(v)) => {
                let vector = pgvector::Vector::from(v);
                let mut near: Vec<(Uuid, f64)> = sqlx::query_as(&format!(
                    "SELECT d.id, min(c.embedding <=> $6) AS distance
                     FROM document_chunks c JOIN documents d ON d.id = c.document_id
                     WHERE {} AND c.embedding IS NOT NULL AND c.embed_model = $5
                     GROUP BY d.id ORDER BY distance LIMIT 50",
                    filters(7)
                ))
                .bind(household_id)
                .bind(query.folder_id)
                .bind(&tag)
                .bind(&kind)
                .bind(embedder.model())
                .bind(&vector)
                .bind(scope.family)
                .bind(&scope.owners)
                .fetch_all(db)
                .await?;
                // The nearest document can still be about something else.
                if let Some(least) = embedder.least_similarity() {
                    let best = near.first().map_or(0.0, |(_, d)| 1.0 - d);
                    near.retain(|(_, d)| 1.0 - d >= least.max(best - meaning::MARGIN));
                }
                lists.push(near.into_iter().map(|(id, _)| id).collect());
                query_vector = Some((vector, embedder.model().to_string()));
            }
            Ok(None) => {}
            Err(e) => tracing::warn!("query embedding failed, text search only: {e}"),
        }
    }

    let ranked = rrf(&lists, 60.0);
    let total = ranked.len() as i64;
    let page: Vec<Uuid> = ranked
        .into_iter()
        .skip(offset as usize)
        .take(limit as usize)
        .collect();
    let mut items = sqlx::query_as::<_, Document>(&format!(
        "{SELECT} WHERE d.household_id = $1 AND d.id = ANY($2)"
    ))
    .bind(household_id)
    .bind(&page)
    .fetch_all(db)
    .await?;
    let pos: HashMap<Uuid, usize> = page.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    items.sort_by_key(|d| pos[&d.id]);
    let mut found = snippets(db, &page, tsq.as_deref(), query_vector.as_ref()).await?;
    for d in &mut items {
        if let Some((page, text)) = found.remove(&d.id) {
            d.page = page;
            d.snippet = Some(text);
        }
    }
    Ok(DocumentPage { items, total })
}

pub async fn tags(db: &PgPool, v: &Viewer) -> Result<Vec<TagCount>> {
    Ok(sqlx::query_as(&format!(
        "SELECT t AS tag, count(*) AS count FROM documents d, unnest(d.tags) t
         WHERE d.household_id = $1 AND {} GROUP BY t ORDER BY count(*) DESC, t",
        Viewer::sql("d.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind_list())
    .fetch_all(db)
    .await?)
}

// ---------- folders ----------

fn folder_select(cond: &str) -> String {
    format!(
        "SELECT f.id, f.parent_id, f.name, f.space_id,
                (SELECT count(*) FROM documents d WHERE d.folder_id = f.id AND {}) AS document_count
         FROM folders f WHERE f.household_id = $1 AND {} AND {cond}",
        Viewer::sql("d.space_id", 2),
        Viewer::sql("f.space_id", 2)
    )
}

pub async fn list_folders(db: &PgPool, v: &Viewer) -> Result<Vec<Folder>> {
    Ok(
        sqlx::query_as(&format!("{} ORDER BY lower(f.name)", folder_select("TRUE")))
            .bind(v.household_id)
            .bind(v.bind_list())
            .fetch_all(db)
            .await?,
    )
}

async fn get_folder(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Folder> {
    sqlx::query_as(&folder_select("f.id = $3"))
        .bind(v.household_id)
        .bind(v.bind())
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("folder"))
}

fn folder_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 80 {
        return Err(Error::validation("folder name must be 1–80 characters"));
    }
    Ok(n.to_string())
}

pub async fn create_folder(db: &PgPool, v: &Viewer, input: NewFolder) -> Result<Folder> {
    let name = folder_name(&input.name)?;
    if let Some(p) = input.parent_id {
        get_folder(db, v, p).await?;
    }
    // A folder in another one is in its space.
    let space = match input.space {
        Some(s) => s,
        None => folder_space(db, v, input.parent_id).await?,
    };
    let id = new_id();
    sqlx::query(
        "INSERT INTO folders (id, household_id, parent_id, name, space_id, created_by)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(input.parent_id)
    .bind(name)
    .bind(v.resolve(db, space).await?)
    .bind(v.user_id)
    .execute(db)
    .await?;
    get_folder(db, v, id).await
}

pub async fn update_folder(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    input: UpdateFolder,
) -> Result<Folder> {
    let household_id = v.household_id;
    get_folder(db, v, id).await?;
    let name = input.name.as_deref().map(folder_name).transpose()?;
    if let Some(Some(parent)) = input.parent_id {
        get_folder(db, v, parent).await?;
        // The new parent must not be the folder itself or one of its descendants.
        let (cycle,): (bool,) = sqlx::query_as(
            "WITH RECURSIVE sub AS (
                SELECT id FROM folders WHERE id = $1
                UNION ALL SELECT f.id FROM folders f JOIN sub ON f.parent_id = sub.id
             ) SELECT EXISTS (SELECT 1 FROM sub WHERE id = $2)",
        )
        .bind(id)
        .bind(parent)
        .fetch_one(db)
        .await?;
        if cycle {
            return Err(Error::validation("a folder cannot move inside itself"));
        }
    }
    sqlx::query(
        "UPDATE folders SET name = coalesce($3, name),
                parent_id = CASE WHEN $4 THEN $5 ELSE parent_id END
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .bind(name)
    .bind(input.parent_id.is_some())
    .bind(input.parent_id.flatten())
    .execute(db)
    .await?;
    crate::storage::place::relayout_documents(db, household_id).await?;
    get_folder(db, v, id).await
}

/// Delete a folder; its documents and sub-folders move to its parent.
pub async fn delete_folder(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    let folder = get_folder(db, v, id).await?;
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE documents SET folder_id = $2 WHERE folder_id = $1")
        .bind(id)
        .bind(folder.parent_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE folders SET parent_id = $2 WHERE parent_id = $1")
        .bind(id)
        .bind(folder.parent_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM folders WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    crate::storage::place::relayout_documents(db, v.household_id).await?;
    Ok(())
}

// ---------- search snippets ----------

/// Marks around matched words in `ts_headline`, removed before sending.
const MARK_START: char = '⟦';
const MARK_STOP: char = '⟧';

/// The best passage of each document: the one matching the words best, else the one closest in
/// meaning. Returns the page and the text, trimmed to about 35 words.
async fn snippets(
    db: &PgPool,
    ids: &[Uuid],
    tsq: Option<&str>,
    vector: Option<&(pgvector::Vector, String)>,
) -> Result<HashMap<Uuid, (Option<i32>, String)>> {
    let mut out: HashMap<Uuid, (Option<i32>, String)> = HashMap::new();
    if ids.is_empty() {
        return Ok(out);
    }
    if let Some(tsq) = tsq {
        let rows: Vec<(Uuid, Option<i32>, String)> = sqlx::query_as(&format!(
            "SELECT DISTINCT ON (c.document_id) c.document_id, c.page,
                    ts_headline('simple', c.text, to_tsquery('simple', $2),
                        'MaxWords=35, MinWords=15, ShortWord=2, MaxFragments=2,
                         FragmentDelimiter=\" … \", StartSel={MARK_START}, StopSel={MARK_STOP}')
             FROM document_chunks c
             WHERE c.document_id = ANY($1) AND c.search @@ to_tsquery('simple', $2)
             ORDER BY c.document_id, ts_rank(c.search, to_tsquery('simple', $2)) DESC, c.ord"
        ))
        .bind(ids)
        .bind(tsq)
        .fetch_all(db)
        .await?;
        for (id, page, text) in rows {
            let text = text.replace([MARK_START, MARK_STOP], "");
            out.insert(id, (page, clean_snippet(&text)));
        }
    }
    if let Some((vector, model)) = vector {
        let missing: Vec<Uuid> = ids
            .iter()
            .copied()
            .filter(|id| !out.contains_key(id))
            .collect();
        if !missing.is_empty() {
            let rows: Vec<(Uuid, Option<i32>, String)> = sqlx::query_as(
                "SELECT DISTINCT ON (c.document_id) c.document_id, c.page, left(c.text, 400)
                 FROM document_chunks c
                 WHERE c.document_id = ANY($1) AND c.embedding IS NOT NULL AND c.embed_model = $3
                 ORDER BY c.document_id, c.embedding <=> $2",
            )
            .bind(&missing)
            .bind(vector)
            .bind(model)
            .fetch_all(db)
            .await?;
            for (id, page, text) in rows {
                out.insert(id, (page, clean_snippet(reader::truncate(&text, 240))));
            }
        }
    }
    Ok(out)
}

/// One line of text: whitespace collapsed.
fn clean_snippet(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------- tags ----------

/// Rename a tag on every document the member can see; renaming onto an existing tag merges them.
/// Returns how many documents changed.
pub async fn rename_tag(db: &PgPool, v: &Viewer, from: &str, to: &str) -> Result<u64> {
    let from = normalize_tags([from.to_string()]);
    let to = normalize_tags([to.to_string()]);
    let (Some(from), Some(to)) = (from.first(), to.first()) else {
        return Err(Error::validation("a tag needs a name"));
    };
    if from == to {
        return Ok(0);
    }
    let r = sqlx::query(&format!(
        "UPDATE documents d SET tags = (
            SELECT coalesce(array_agg(t ORDER BY o), '{{}}') FROM (
                SELECT CASE WHEN t = $2 THEN $3 ELSE t END AS t, min(o) AS o
                FROM unnest(d.tags) WITH ORDINALITY u(t, o) GROUP BY 1
            ) s)
         WHERE d.household_id = $1 AND $2 = ANY(d.tags) AND {}",
        Viewer::sql("d.space_id", 4)
    ))
    .bind(v.household_id)
    .bind(from)
    .bind(to)
    .bind(v.bind())
    .execute(db)
    .await?;
    Ok(r.rows_affected())
}

/// Take a tag off every document the member can see. Returns how many documents changed.
pub async fn delete_tag(db: &PgPool, v: &Viewer, tag: &str) -> Result<u64> {
    let Some(tag) = normalize_tags([tag.to_string()]).pop() else {
        return Ok(0);
    };
    let r = sqlx::query(&format!(
        "UPDATE documents d SET tags = array_remove(d.tags, $2)
         WHERE d.household_id = $1 AND $2 = ANY(d.tags) AND {}",
        Viewer::sql("d.space_id", 3)
    ))
    .bind(v.household_id)
    .bind(tag)
    .bind(v.bind())
    .execute(db)
    .await?;
    Ok(r.rows_affected())
}

// ---------- reading ----------

/// A member changed a document's file: read it again. What they or an earlier reading filled in
/// (title, date, kind, tags, folder) stays. From now on the file is theirs, not a scan of Homy's
/// to give a text layer to.
pub(crate) async fn file_changed(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query(
        "UPDATE documents d SET status = 'pending', text_layer_checked = true,
                -- An image keeps the text read on it, unless the image is another one now.
                content_text = CASE WHEN f.mime LIKE 'image/%' THEN '' ELSE d.content_text END
         FROM files f WHERE d.id = $1 AND f.id = d.file_id",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    homy_jobs::enqueue(
        &mut *tx,
        homy_jobs::NewJob::new(INDEX_JOB, json!({ "document_id": id })).household(household_id),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Replace a scanned document's file with the same scan carrying its text layer.
pub(crate) async fn searchable_scan(
    db: &PgPool,
    storage: &Stores,
    document_id: Uuid,
    filename: &str,
    old: Uuid,
    pdf: Bytes,
) -> Result<()> {
    let (household_id, created_by, owner): (Uuid, Option<Uuid>, Uuid) =
        sqlx::query_as("SELECT household_id, created_by, space_id FROM files WHERE id = $1")
            .bind(old)
            .fetch_one(db)
            .await?;
    let new = crate::files::store(
        db,
        storage,
        household_id,
        created_by,
        owner,
        filename,
        Some("application/pdf"),
        pdf,
    )
    .await?;
    let swapped = sqlx::query("UPDATE documents SET file_id = $3 WHERE id = $1 AND file_id = $2")
        .bind(document_id)
        .bind(old)
        .bind(new)
        .execute(db)
        .await?
        .rows_affected();
    // A file that changed meanwhile stays; the copy made here goes.
    let gone = if swapped == 1 { old } else { new };
    crate::files::release(db, storage, gone).await?;
    crate::storage::place::relayout_item(db, household_id, "documents", document_id).await
}
/// Read a document, fill the metadata the member left empty with what the reader found, cut its
/// text into passages and embed them. With `reindex`, only the passages are rebuilt from the text
/// already read (no AI). Idempotent.
pub async fn index(
    db: &PgPool,
    storage: &Stores,
    defaults: &AiDefaults,
    models: &Models,
    document_id: Uuid,
    reindex: bool,
) -> Result<()> {
    #[derive(FromRow)]
    struct IndexRow {
        household_id: Uuid,
        title: String,
        kind: String,
        filename: String,
        mime: String,
        doc_date: Option<NaiveDate>,
        tags: Vec<String>,
        tags_set_by_member: bool,
        file_id: Uuid,
        content_text: String,
        created_by: Option<Uuid>,
        imported: bool,
        /// A member changed the file: it is no longer the scan Homy made.
        edited: bool,
    }
    let row: Option<IndexRow> = sqlx::query_as(
        "SELECT d.household_id, d.title, d.kind, f.filename, f.mime, d.doc_date, d.tags,
                d.tags_set_by_member, d.file_id, d.content_text, d.created_by,
                f.import_id IS NOT NULL AS imported,
                EXISTS (SELECT 1 FROM file_versions v WHERE v.of_file_id = f.id) AS edited
         FROM documents d JOIN files f ON f.id = d.file_id WHERE d.id = $1",
    )
    .bind(document_id)
    .fetch_optional(db)
    .await?;
    let Some(row) = row else {
        return Ok(()); // deleted meanwhile
    };
    let household_id = row.household_id;
    let embedder = ai::embedder(db, household_id, defaults, models).await?;

    if reindex {
        let pages = vec![row.content_text];
        return store_chunks(
            db,
            embedder.as_ref(),
            household_id,
            document_id,
            &row.title,
            &pages,
            false,
        )
        .await;
    }

    let file = crate::files::content(db, storage, household_id, row.file_id).await?;
    let auto_title = row.title == title_from_filename(&row.filename);
    let needs_meta = auto_title || row.tags.is_empty() || row.doc_date.is_none();
    let readable = row.mime.starts_with("image/") || row.mime == "application/pdf";
    let short = row.content_text.trim().chars().count() < MIN_TEXT;
    // Imported folders can hold thousands of files: they aren't read by the AI on their own.
    let classify = !row.imported && (needs_meta || (readable && short));
    let reading = Reader {
        db,
        defaults,
        models,
        household_id,
        uploader: row.created_by,
    }
    .read(
        file,
        Options {
            classify,
            // Images keep a transcription made earlier (e.g. by the inbox).
            known_text: Some(row.content_text.clone()).filter(|t| !t.trim().is_empty()),
        },
    )
    .await?;
    // A scan Homy made gets its text layer, so it can be searched outside Homy too. Files of an
    // imported folder are the member's own and stay as they are.
    if let Some(pdf) = reading
        .searchable
        .clone()
        .filter(|_| !row.imported && !row.edited)
    {
        searchable_scan(db, storage, document_id, &row.filename, row.file_id, pdf).await?;
        sqlx::query("UPDATE documents SET text_layer_checked = true WHERE id = $1")
            .bind(document_id)
            .execute(db)
            .await?;
    }
    let text = reading.text();

    let x = reading.extraction.as_ref();
    let new_title = x
        .filter(|_| auto_title)
        .map(|x| reader::truncate(x.title.trim(), 200).to_string())
        .filter(|t| !t.is_empty());
    let new_date = x.and_then(|x| x.date());
    let settings = settings::get(db, household_id).await?;
    let new_tags = if row.tags_set_by_member {
        None
    } else {
        let year = row.doc_date.or(new_date).map(|d| d.year().to_string());
        let auto = auto_tags(&settings, x.filter(|x| !x.guessed), year);
        Some(merge_tags(&row.tags, auto, settings.tags.max)).filter(|t| *t != row.tags)
    };
    // Only replace the kind when the member left it as "other".
    let new_kind = x
        .map(|x| x.kind.clone())
        .filter(|k| KINDS.contains(&k.as_str()) && k != "other");

    sqlx::query(
        "UPDATE documents SET content_text = $2, status = 'indexed',
            title = coalesce($3, title),
            tags = CASE WHEN tags_set_by_member THEN tags ELSE coalesce($4, tags) END,
            doc_date = coalesce(doc_date, $5),
            kind = CASE WHEN kind = 'other' THEN coalesce($6, kind) ELSE kind END,
            reading = coalesce($7, reading)
         WHERE id = $1",
    )
    .bind(document_id)
    .bind(&text)
    .bind(&new_title)
    .bind(new_tags)
    .bind(new_date)
    .bind(new_kind)
    .bind(x.map(Json))
    .execute(db)
    .await?;

    let title = new_title.unwrap_or(row.title);
    store_chunks(
        db,
        embedder.as_ref(),
        household_id,
        document_id,
        &title,
        &reading.pages,
        reading.paged,
    )
    .await?;
    // Its kind, date and reading are final now: into its folder, then on to its storage. A kind
    // that rules guessed waits for a member to file the document.
    let guessed = x.is_some_and(|x| x.guessed);
    if !(guessed && row.kind == "other") {
        filing::file(db, document_id).await?;
    }
    crate::storage::place::relayout_item(db, household_id, "documents", document_id).await?;

    // Entries the household lets documents make on their own (a QR-bill's bill…). A refusal
    // leaves them as suggestions; it doesn't fail the reading.
    if let Err(e) = entries::auto(db, household_id, document_id).await {
        tracing::warn!(%document_id, "automatic entries: {e}");
    }
    // What it could still give waits in the Inbox of who added it.
    if let Err(e) = entries::tell(db, household_id, document_id).await {
        tracing::warn!(%document_id, "suggestions for the Inbox: {e}");
    }

    // Apps that react to a document being read.
    if let Some(x) = x.filter(|x| !x.guessed)
        && crate::apps::enabled(db, household_id)
            .await?
            .contains(crate::apps::AppId::Money)
        && let Err(e) =
            crate::apps::money::merchants::on_document_indexed(db, household_id, document_id, x)
                .await
    {
        tracing::warn!(%document_id, "money: {e}");
    }
    Ok(())
}

/// Tags the household adds on its own: who issued the document, its year, then the AI's.
fn auto_tags(
    s: &settings::DocumentSettings,
    x: Option<&Extraction>,
    year: Option<String>,
) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(x) = x
        && s.tags.issuer
        && !x.issuer.trim().is_empty()
    {
        out.push(x.issuer.clone());
    }
    if s.tags.year {
        out.extend(year);
    }
    if let Some(x) = x {
        out.extend(x.tags.iter().cloned());
    }
    out
}

/// A document's tags plus automatic ones, up to `max` (tags already there always stay).
fn merge_tags(current: &[String], new: Vec<String>, max: u8) -> Vec<String> {
    let keep = current.len().max(max as usize);
    let mut tags = normalize_tags(current.iter().cloned().chain(new));
    tags.truncate(keep);
    tags
}

/// Add tags to a document unless a member chose its tags, within the household's limit.
pub async fn add_auto_tags(db: &PgPool, document_id: Uuid, tags: &[&str]) -> Result<()> {
    let row: Option<(Uuid, Vec<String>, bool)> = sqlx::query_as(
        "SELECT household_id, tags, tags_set_by_member FROM documents WHERE id = $1",
    )
    .bind(document_id)
    .fetch_optional(db)
    .await?;
    let Some((household_id, current, by_member)) = row else {
        return Ok(());
    };
    if by_member {
        return Ok(());
    }
    let max = settings::get(db, household_id).await?.tags.max;
    let merged = merge_tags(&current, tags.iter().map(|t| t.to_string()).collect(), max);
    if merged != current {
        sqlx::query("UPDATE documents SET tags = $2 WHERE id = $1 AND NOT tags_set_by_member")
            .bind(document_id)
            .bind(merged)
            .execute(db)
            .await?;
    }
    Ok(())
}

/// Put an automatically filed document back outside any folder; it then stays where it is.
pub async fn unfile(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Document> {
    spaces::editable_space(db, v, "documents", id).await?;
    let changed = sqlx::query(
        "UPDATE documents SET folder_id = NULL, auto_filed = false, folder_set_by_member = true
         WHERE id = $1 AND household_id = $2 AND auto_filed",
    )
    .bind(id)
    .bind(v.household_id)
    .execute(db)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(Error::Conflict(
            "this document wasn't filed automatically".into(),
        ));
    }
    crate::storage::place::relayout_item(db, v.household_id, "documents", id).await?;
    get_document(db, v, id).await
}

/// File every document of the household that isn't in a folder yet and wasn't placed by a
/// member, by the current rules. Returns how many moved.
pub async fn organize(db: &PgPool, v: &Viewer) -> Result<u64> {
    let ids: Vec<Uuid> = sqlx::query_scalar(&format!(
        "SELECT d.id FROM documents d
         WHERE d.household_id = $1 AND d.folder_id IS NULL AND NOT d.folder_set_by_member
           AND d.status = 'indexed' AND {}",
        Viewer::sql("d.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    let mut moved = 0;
    for id in ids {
        if filing::file(db, id).await?.is_some() {
            moved += 1;
        }
    }
    if moved > 0 {
        crate::storage::place::relayout_documents(db, v.household_id).await?;
    }
    Ok(moved)
}

/// Replace a document's passages, embedded when the household has an embedder.
async fn store_chunks(
    db: &PgPool,
    embedder: Option<&ai::TextEmbedder<'_>>,
    household_id: Uuid,
    document_id: Uuid,
    title: &str,
    pages: &[String],
    paged: bool,
) -> Result<()> {
    let pieces = chunks::split(pages, paged);
    let mut vectors: Vec<Option<pgvector::Vector>> = vec![None; pieces.len()];
    let mut model = None;
    if let Some(embedder) = embedder {
        let inputs: Vec<String> = pieces
            .iter()
            .map(|c| meaning::input(title, &c.text))
            .collect();
        match meaning::passages(embedder, &inputs).await {
            Ok(v) => {
                vectors = v.into_iter().map(Some).collect();
                model = Some(embedder.model());
            }
            Err(e) => tracing::warn!(%document_id, "embedding skipped: {e}"),
        }
    }
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM document_chunks WHERE document_id = $1")
        .bind(document_id)
        .execute(&mut *tx)
        .await?;
    for (ord, (c, vector)) in pieces.iter().zip(vectors).enumerate() {
        sqlx::query(
            "INSERT INTO document_chunks (id, document_id, household_id, page, ord, text,
                                          embedding, embed_model)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(new_id())
        .bind(document_id)
        .bind(household_id)
        .bind(c.page)
        .bind(ord as i32)
        .bind(&c.text)
        .bind(&vector)
        .bind(vector.as_ref().and(model))
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Mark a document whose indexing gave up.
pub async fn mark_failed(db: &PgPool, document_id: Uuid) -> Result<()> {
    sqlx::query("UPDATE documents SET status = 'failed' WHERE id = $1")
        .bind(document_id)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_normalized() {
        assert_eq!(
            normalize_tags(vec![
                " Home ".into(),
                "#home".into(),
                "".into(),
                "Car".into()
            ]),
            vec!["home", "car"]
        );
    }

    #[test]
    fn titles_and_mimes() {
        assert_eq!(
            title_from_filename("lease_2024-final.pdf"),
            "lease 2024 final"
        );
        assert_eq!(files::guess_mime("a.PDF", None), "application/pdf");
        assert_eq!(files::guess_mime("a.bin", Some("image/png")), "image/png");
    }

    #[test]
    fn tsquery_is_sanitized() {
        assert_eq!(prefix_tsquery("bail 2024!").unwrap(), "bail:* & 2024:*");
        assert_eq!(prefix_tsquery("'); drop").unwrap(), "drop:*");
        assert!(prefix_tsquery("!!").is_none());
    }

    #[test]
    fn rrf_merges() {
        let a = Uuid::now_v7();
        let b = Uuid::now_v7();
        let c = Uuid::now_v7();
        let r = rrf(&[vec![a, b], vec![b, c]], 60.0);
        assert_eq!(r[0], b);
        assert_eq!(r.len(), 3);
    }
}
