//! Household documents: blobs, folders, tags, indexing and hybrid search.

use crate::ai::{self, AiDefaults};
use crate::error::{Error, Result};
use crate::new_id;
use bytes::Bytes;
use chrono::{DateTime, NaiveDate, Utc};
use homy_ai::{Attachment, ExtractRequest};
use homy_storage::Storage;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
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
    "other",
];

const MAX_TEXT: usize = 200_000;
const EMBED_CHARS: usize = 8_000;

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
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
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
    pub tag: Option<String>,
    pub kind: Option<String>,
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
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Folder {
    pub id: Uuid,
    pub parent_id: Option<Uuid>,
    pub name: String,
    pub document_count: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewFolder {
    pub name: String,
    pub parent_id: Option<Uuid>,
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

pub struct FileContent {
    pub bytes: Bytes,
    pub mime: String,
    pub filename: String,
}

const SELECT: &str = "SELECT d.id, d.folder_id, d.title, d.kind, d.doc_date, d.notes, d.tags, \
     d.status, f.filename, f.mime, f.size_bytes, d.created_at, d.updated_at \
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

fn title_from_filename(filename: &str) -> String {
    let stem = match filename.rsplit_once('.') {
        Some((s, _)) if !s.is_empty() => s,
        _ => filename,
    };
    let t = stem.replace(['_', '-'], " ");
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() { "Untitled".into() } else { t }
}

async fn check_folder(db: &PgPool, household_id: Uuid, folder_id: Option<Uuid>) -> Result<()> {
    if let Some(id) = folder_id {
        let ok: Option<(Uuid,)> =
            sqlx::query_as("SELECT id FROM folders WHERE id = $1 AND household_id = $2")
                .bind(id)
                .bind(household_id)
                .fetch_optional(db)
                .await?;
        if ok.is_none() {
            return Err(Error::validation("folder does not exist"));
        }
    }
    Ok(())
}

/// Store a file and create its document; enqueues indexing.
pub async fn upload(
    db: &PgPool,
    storage: &Storage,
    household_id: Uuid,
    user_id: Uuid,
    input: NewDocument,
) -> Result<Document> {
    if input.bytes.is_empty() {
        return Err(Error::validation("file is empty"));
    }
    let filename = {
        let f = input
            .filename
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .trim();
        if f.is_empty() {
            "file".to_string()
        } else {
            f.to_string()
        }
    };
    let kind = input.kind.unwrap_or_else(|| "other".into());
    check_kind(&kind)?;
    check_folder(db, household_id, input.folder_id).await?;
    let mime = guess_mime(&filename, input.mime.as_deref());
    let sha = format!("{:x}", Sha256::digest(&input.bytes));
    let key = format!("households/{household_id}/{sha}");

    let exists: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM files WHERE household_id = $1 AND storage_key = $2 LIMIT 1")
            .bind(household_id)
            .bind(&key)
            .fetch_optional(db)
            .await?;
    if exists.is_none() {
        storage
            .put(&key, input.bytes.clone())
            .await
            .map_err(Error::internal)?;
    }

    let title = input
        .title
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| title_from_filename(&filename));
    let file_id = new_id();
    let doc_id = new_id();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO files (id, household_id, storage_key, sha256, filename, mime, size_bytes, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(file_id)
    .bind(household_id)
    .bind(&key)
    .bind(&sha)
    .bind(&filename)
    .bind(&mime)
    .bind(input.bytes.len() as i64)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO documents (id, household_id, file_id, folder_id, title, kind, tags, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(doc_id)
    .bind(household_id)
    .bind(file_id)
    .bind(input.folder_id)
    .bind(&title)
    .bind(&kind)
    .bind(normalize_tags(input.tags))
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    homy_jobs::enqueue(
        &mut *tx,
        homy_jobs::NewJob::new(INDEX_JOB, json!({ "document_id": doc_id })).household(household_id),
    )
    .await?;
    tx.commit().await?;
    get_document(db, household_id, doc_id).await
}

pub async fn get_document(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<Document> {
    sqlx::query_as::<_, Document>(&format!("{SELECT} WHERE d.id = $1 AND d.household_id = $2"))
        .bind(id)
        .bind(household_id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("document"))
}

pub async fn get_detail(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<DocumentDetail> {
    let document = get_document(db, household_id, id).await?;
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

pub async fn update(
    db: &PgPool,
    household_id: Uuid,
    id: Uuid,
    input: UpdateDocument,
) -> Result<Document> {
    get_document(db, household_id, id).await?;
    if let Some(k) = &input.kind {
        check_kind(k)?;
    }
    if let Some(Some(f)) = input.folder_id {
        check_folder(db, household_id, Some(f)).await?;
    }
    let title = match input.title.map(|t| t.trim().to_string()) {
        Some(t) if t.is_empty() => return Err(Error::validation("title is required")),
        t => t,
    };
    sqlx::query(
        "UPDATE documents SET
            title = coalesce($3, title),
            kind = coalesce($4, kind),
            doc_date = CASE WHEN $5 THEN $6 ELSE doc_date END,
            notes = coalesce($7, notes),
            tags = coalesce($8, tags),
            folder_id = CASE WHEN $9 THEN $10 ELSE folder_id END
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
    get_document(db, household_id, id).await
}

/// Delete a document, its file row and, when no other file uses it, the blob.
pub async fn delete(db: &PgPool, storage: &Storage, household_id: Uuid, id: Uuid) -> Result<()> {
    let mut tx = db.begin().await?;
    let row: Option<(Uuid, String)> = sqlx::query_as(
        "DELETE FROM documents d USING files f
         WHERE d.id = $1 AND d.household_id = $2 AND f.id = d.file_id
         RETURNING f.id, f.storage_key",
    )
    .bind(id)
    .bind(household_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((file_id, key)) = row else {
        return Err(Error::not_found("document"));
    };
    sqlx::query("DELETE FROM files WHERE id = $1 AND NOT EXISTS (SELECT 1 FROM documents WHERE file_id = $1)")
        .bind(file_id)
        .execute(&mut *tx)
        .await?;
    let (others,): (i64,) = sqlx::query_as("SELECT count(*) FROM files WHERE storage_key = $1")
        .bind(&key)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    if others == 0
        && let Err(e) = storage.delete(&key).await
    {
        tracing::warn!("could not delete blob {key}: {e}");
    }
    Ok(())
}

pub async fn file(
    db: &PgPool,
    storage: &Storage,
    household_id: Uuid,
    id: Uuid,
) -> Result<FileContent> {
    let row: Option<(String, String, String)> = sqlx::query_as(
        "SELECT f.storage_key, f.mime, f.filename FROM documents d JOIN files f ON f.id = d.file_id
         WHERE d.id = $1 AND d.household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .fetch_optional(db)
    .await?;
    let (key, mime, filename) = row.ok_or_else(|| Error::not_found("document"))?;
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

const FILTERS: &str = "d.household_id = $1
    AND ($2::uuid IS NULL OR d.folder_id = $2)
    AND ($3::text IS NULL OR $3 = ANY(d.tags))
    AND ($4::text IS NULL OR d.kind = $4)";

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
    household_id: Uuid,
    query: DocumentQuery,
    defaults: &AiDefaults,
) -> Result<DocumentPage> {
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
        let items = sqlx::query_as::<_, Document>(&format!(
            "{SELECT} WHERE {FILTERS}
             ORDER BY coalesce(d.doc_date, d.created_at::date) DESC, d.created_at DESC
             LIMIT $5 OFFSET $6"
        ))
        .bind(household_id)
        .bind(query.folder_id)
        .bind(&tag)
        .bind(&kind)
        .bind(limit)
        .bind(offset)
        .fetch_all(db)
        .await?;
        let (total,): (i64,) =
            sqlx::query_as(&format!("SELECT count(*) FROM documents d WHERE {FILTERS}"))
                .bind(household_id)
                .bind(query.folder_id)
                .bind(&tag)
                .bind(&kind)
                .fetch_one(db)
                .await?;
        return Ok(DocumentPage { items, total });
    };

    let tsq = prefix_tsquery(&q);
    let text: Vec<(Uuid,)> = sqlx::query_as(&format!(
        "SELECT d.id FROM documents d
         WHERE {FILTERS} AND (
            ($6::text IS NOT NULL AND d.search @@ to_tsquery('simple', $6))
            OR d.title % $5 OR d.title ILIKE '%' || $5 || '%'
         )
         ORDER BY coalesce(ts_rank(d.search, to_tsquery('simple', coalesce($6, ''))), 0)
                  + similarity(d.title, $5) DESC
         LIMIT 50"
    ))
    .bind(household_id)
    .bind(query.folder_id)
    .bind(&tag)
    .bind(&kind)
    .bind(&q)
    .bind(&tsq)
    .fetch_all(db)
    .await?;
    let mut lists = vec![text.into_iter().map(|(id,)| id).collect::<Vec<_>>()];

    if let Some(embedder) = ai::embedder(db, household_id, defaults).await? {
        match embedder.embed(std::slice::from_ref(&q)).await {
            Ok(mut v) if !v.is_empty() => {
                let vector = pgvector::Vector::from(v.swap_remove(0));
                let near: Vec<(Uuid,)> = sqlx::query_as(&format!(
                    "SELECT d.id FROM documents d
                     WHERE {FILTERS} AND d.embedding IS NOT NULL AND d.embed_model = $5
                     ORDER BY d.embedding <=> $6 LIMIT 50"
                ))
                .bind(household_id)
                .bind(query.folder_id)
                .bind(&tag)
                .bind(&kind)
                .bind(embedder.model())
                .bind(vector)
                .fetch_all(db)
                .await?;
                lists.push(near.into_iter().map(|(id,)| id).collect());
            }
            Ok(_) => {}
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
    Ok(DocumentPage { items, total })
}

pub async fn tags(db: &PgPool, household_id: Uuid) -> Result<Vec<TagCount>> {
    Ok(sqlx::query_as(
        "SELECT t AS tag, count(*) AS count FROM documents, unnest(tags) t
         WHERE household_id = $1 GROUP BY t ORDER BY count(*) DESC, t LIMIT 200",
    )
    .bind(household_id)
    .fetch_all(db)
    .await?)
}

// ---------- folders ----------

pub async fn list_folders(db: &PgPool, household_id: Uuid) -> Result<Vec<Folder>> {
    Ok(sqlx::query_as(
        "SELECT f.id, f.parent_id, f.name,
                (SELECT count(*) FROM documents d WHERE d.folder_id = f.id) AS document_count
         FROM folders f WHERE f.household_id = $1 ORDER BY lower(f.name)",
    )
    .bind(household_id)
    .fetch_all(db)
    .await?)
}

async fn get_folder(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<Folder> {
    sqlx::query_as(
        "SELECT f.id, f.parent_id, f.name,
                (SELECT count(*) FROM documents d WHERE d.folder_id = f.id) AS document_count
         FROM folders f WHERE f.id = $1 AND f.household_id = $2",
    )
    .bind(id)
    .bind(household_id)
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

pub async fn create_folder(db: &PgPool, household_id: Uuid, input: NewFolder) -> Result<Folder> {
    let name = folder_name(&input.name)?;
    if let Some(p) = input.parent_id {
        get_folder(db, household_id, p).await?;
    }
    let id = new_id();
    sqlx::query("INSERT INTO folders (id, household_id, parent_id, name) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(household_id)
        .bind(input.parent_id)
        .bind(name)
        .execute(db)
        .await?;
    get_folder(db, household_id, id).await
}

pub async fn update_folder(
    db: &PgPool,
    household_id: Uuid,
    id: Uuid,
    input: UpdateFolder,
) -> Result<Folder> {
    get_folder(db, household_id, id).await?;
    let name = input.name.as_deref().map(folder_name).transpose()?;
    if let Some(Some(parent)) = input.parent_id {
        get_folder(db, household_id, parent).await?;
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
    get_folder(db, household_id, id).await
}

/// Delete a folder; its documents and sub-folders move to its parent.
pub async fn delete_folder(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<()> {
    let folder = get_folder(db, household_id, id).await?;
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
    Ok(())
}

// ---------- indexing ----------

#[derive(Debug, Deserialize)]
struct Suggestion {
    #[serde(default)]
    text: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    date: String,
    #[serde(default)]
    kind: String,
}

fn suggestion_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "text": { "type": "string", "description": "Full text transcription; empty if already provided" },
            "title": { "type": "string", "description": "Short human title, in the document's language" },
            "tags": { "type": "array", "items": { "type": "string" }, "description": "1-5 lowercase tags" },
            "date": { "type": "string", "description": "Document date as YYYY-MM-DD, or empty" },
            "kind": { "type": "string", "enum": KINDS }
        },
        "required": ["text", "title", "tags", "date", "kind"],
        "additionalProperties": false
    })
}

const SYSTEM: &str = "You file household paperwork. Read the document and describe it for a \
    family's archive: a short specific title (e.g. \"Lease – Rue du Lac 12\"), a few tags, the \
    document date and its kind. Use the document's own language for the title.";

fn truncate(s: &str, max: usize) -> &str {
    match s.char_indices().nth(max) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

async fn pdf_text(bytes: Bytes) -> String {
    tokio::task::spawn_blocking(move || pdf_extract::extract_text_from_mem(&bytes).ok())
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Extract text, fill empty metadata with AI suggestions, and embed. Idempotent.
pub async fn index(
    db: &PgPool,
    storage: &Storage,
    defaults: &AiDefaults,
    document_id: Uuid,
) -> Result<()> {
    #[derive(FromRow)]
    struct IndexRow {
        household_id: Uuid,
        title: String,
        filename: String,
        mime: String,
        doc_date: Option<NaiveDate>,
        tags: Vec<String>,
        storage_key: String,
    }
    let row: Option<IndexRow> = sqlx::query_as(
        "SELECT d.household_id, d.title, f.filename, f.mime, d.doc_date, d.tags, f.storage_key
         FROM documents d JOIN files f ON f.id = d.file_id WHERE d.id = $1",
    )
    .bind(document_id)
    .fetch_optional(db)
    .await?;
    let Some(IndexRow {
        household_id,
        title,
        filename,
        mime,
        doc_date,
        tags,
        storage_key: key,
    }) = row
    else {
        return Ok(()); // deleted meanwhile
    };
    let bytes = storage.get(&key).await.map_err(Error::internal)?;

    let mut text = if mime == "application/pdf" {
        pdf_text(bytes.clone()).await
    } else if mime.starts_with("text/") || mime == "application/json" {
        String::from_utf8_lossy(&bytes).into_owned()
    } else {
        String::new()
    };
    text = truncate(text.trim(), MAX_TEXT).to_string();

    let auto_title = title == title_from_filename(&filename);
    let mut new_title = None;
    let mut new_tags = None;
    let mut new_date = None;
    let mut new_kind = None;

    if let Some(provider) = ai::provider_if_ready(db, household_id, defaults).await? {
        let readable = mime.starts_with("image/") || mime == "application/pdf";
        let needs_reading = readable && text.chars().count() < 50;
        let needs_meta = auto_title || tags.is_empty() || doc_date.is_none();
        let req = if needs_reading {
            Some(ExtractRequest {
                system: SYSTEM.into(),
                instructions: "Transcribe all text in this document into `text`, then describe it."
                    .into(),
                schema: suggestion_schema(),
                attachments: vec![Attachment::new(bytes.to_vec(), mime.clone())],
            })
        } else if needs_meta && !text.is_empty() {
            Some(ExtractRequest {
                system: SYSTEM.into(),
                instructions: format!(
                    "File name: {filename}\nLeave `text` empty. Document text:\n\n{}",
                    truncate(&text, 20_000)
                ),
                schema: suggestion_schema(),
                attachments: vec![],
            })
        } else {
            None
        };
        if let Some(req) = req {
            match provider.extract(&req).await {
                Ok(v) => match serde_json::from_value::<Suggestion>(v) {
                    Ok(s) => {
                        if needs_reading && !s.text.trim().is_empty() {
                            text = truncate(s.text.trim(), MAX_TEXT).to_string();
                        }
                        if auto_title && !s.title.trim().is_empty() {
                            new_title = Some(truncate(s.title.trim(), 200).to_string());
                        }
                        if tags.is_empty() && !s.tags.is_empty() {
                            new_tags = Some(normalize_tags(s.tags.into_iter().take(5)));
                        }
                        if doc_date.is_none() {
                            new_date = NaiveDate::parse_from_str(s.date.trim(), "%Y-%m-%d").ok();
                        }
                        if KINDS.contains(&s.kind.as_str()) && s.kind != "other" {
                            new_kind = Some(s.kind);
                        }
                    }
                    Err(e) => tracing::warn!(%document_id, "unexpected AI output: {e}"),
                },
                Err(e) => tracing::warn!(%document_id, "AI indexing skipped: {e}"),
            }
        }
    }

    // Only replace the kind when the user left it as "other".
    sqlx::query(
        "UPDATE documents SET content_text = $2, status = 'indexed',
            title = coalesce($3, title),
            tags = CASE WHEN cardinality(tags) = 0 THEN coalesce($4, tags) ELSE tags END,
            doc_date = coalesce(doc_date, $5),
            kind = CASE WHEN kind = 'other' THEN coalesce($6, kind) ELSE kind END
         WHERE id = $1",
    )
    .bind(document_id)
    .bind(&text)
    .bind(new_title)
    .bind(new_tags)
    .bind(new_date)
    .bind(new_kind)
    .execute(db)
    .await?;

    if let Some(embedder) = ai::embedder(db, household_id, defaults).await? {
        let (title, tags): (String, Vec<String>) =
            sqlx::query_as("SELECT title, tags FROM documents WHERE id = $1")
                .bind(document_id)
                .fetch_one(db)
                .await?;
        let input = format!(
            "{title}\n{}\n{}",
            tags.join(", "),
            truncate(&text, EMBED_CHARS)
        );
        match embedder.embed(&[input]).await {
            Ok(mut v) if !v.is_empty() => {
                sqlx::query("UPDATE documents SET embedding = $2, embed_model = $3 WHERE id = $1")
                    .bind(document_id)
                    .bind(pgvector::Vector::from(v.swap_remove(0)))
                    .bind(embedder.model())
                    .execute(db)
                    .await?;
            }
            Ok(_) => {}
            Err(e) => tracing::warn!(%document_id, "embedding skipped: {e}"),
        }
    }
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
        assert_eq!(guess_mime("a.PDF", None), "application/pdf");
        assert_eq!(guess_mime("a.bin", Some("image/png")), "image/png");
        assert_eq!(
            guess_mime("x", Some("application/octet-stream")),
            "application/octet-stream"
        );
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
