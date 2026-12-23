//! Assistant tools of the Documents app.

use crate::assistant::{ToolCtx, obj, parse, parse_id, spec};
use crate::documents::{self, UpdateDocument};
use crate::error::{Error, Result};
use crate::reader::truncate;
use homy_ai::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &["update_document"];

/// Characters of a document's text one `read_document` call returns.
const READ_CHARS: usize = 12_000;

pub fn tools() -> Vec<ToolSpec> {
    vec![
        spec(
            "search_documents",
            "Search the household's documents (contracts, letters, receipts, manuals) by words or \
             meaning. Each result has the passage that matched and its page; read a document with \
             read_document to answer from it.",
            obj(
                json!({"query": {"type": "string"}, "limit": {"type": "integer", "minimum": 1, "maximum": 20}}),
                &["query"],
            ),
        ),
        spec(
            "read_document",
            "Read a document's text (and its details), to answer a question from it. Long \
             documents come in parts: pass `page` for one page of a PDF, or `offset` for the next \
             part. Name the document (and page) you quote.",
            obj(
                json!({
                    "id": {"type": "string"},
                    "page": {"type": "integer", "minimum": 1},
                    "offset": {"type": "integer", "minimum": 0, "description": "Character to start from"}
                }),
                &["id"],
            ),
        ),
        spec(
            "update_document",
            "Rename a document, change its tags or move it to a folder (by folder name).",
            obj(
                json!({
                    "id": {"type": "string"},
                    "title": {"type": "string"},
                    "tags": {"type": "array", "items": {"type": "string"}, "description": "Replaces the tags"},
                    "folder": {"type": "string", "description": "Folder name; empty string for no folder"}
                }),
                &["id"],
            ),
        ),
    ]
}

#[derive(Deserialize)]
struct QueryInput {
    query: String,
    limit: Option<i64>,
}

#[derive(Deserialize)]
struct ReadInput {
    id: String,
    page: Option<i32>,
    offset: Option<usize>,
}

#[derive(Deserialize)]
struct UpdateInput {
    id: String,
    title: Option<String>,
    tags: Option<Vec<String>>,
    folder: Option<String>,
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    match name {
        "search_documents" => {
            let i: QueryInput = parse(input)?;
            let page = documents::list(
                ctx.db,
                &ctx.viewer,
                documents::DocumentQuery {
                    q: Some(i.query),
                    limit: Some(i.limit.unwrap_or(8).clamp(1, 20)),
                    ..Default::default()
                },
                ctx.ai,
            )
            .await?;
            Ok(json!({"documents": page.items.iter().map(|d| json!({
                "id": d.id, "title": d.title, "kind": d.kind, "date": d.doc_date, "tags": d.tags,
                "private": d.owner_id.is_some(), "passage": d.snippet, "page": d.page,
            })).collect::<Vec<_>>()}))
        }
        "read_document" => {
            let i: ReadInput = parse(input)?;
            let id = parse_id(&i.id)?;
            let detail = documents::get_detail(ctx.db, &ctx.viewer, id).await?;
            let d = &detail.document;
            let text: String = match i.page {
                Some(p) => {
                    let rows: Vec<(String,)> = sqlx::query_as(
                        "SELECT text FROM document_chunks WHERE document_id = $1 AND page = $2
                         ORDER BY ord",
                    )
                    .bind(id)
                    .bind(p)
                    .fetch_all(ctx.db)
                    .await?;
                    if rows.is_empty() {
                        return Err(Error::validation(format!("the document has no page {p}")));
                    }
                    rows.into_iter().map(|r| r.0).collect::<Vec<_>>().join("\n")
                }
                None => {
                    let (text,): (String,) =
                        sqlx::query_as("SELECT content_text FROM documents WHERE id = $1")
                            .bind(id)
                            .fetch_one(ctx.db)
                            .await?;
                    text
                }
            };
            let (page_count,): (Option<i32>,) =
                sqlx::query_as("SELECT max(page) FROM document_chunks WHERE document_id = $1")
                    .bind(id)
                    .fetch_one(ctx.db)
                    .await?;
            let offset = i.offset.unwrap_or(0);
            let rest: String = text.chars().skip(offset).collect();
            let part = truncate(&rest, READ_CHARS).to_string();
            let read = part.chars().count();
            let more = rest.chars().count() > read;
            Ok(json!({
                "document": {
                    "id": d.id, "title": d.title, "kind": d.kind, "date": d.doc_date,
                    "tags": d.tags, "notes": d.notes, "file": d.filename, "pages": page_count,
                },
                "page": i.page,
                "text": part,
                "next_offset": more.then_some(offset + read),
            }))
        }
        "update_document" => {
            let i: UpdateInput = parse(input)?;
            let id = parse_id(&i.id)?;
            let folder_id = match i.folder.as_deref().map(str::trim) {
                None => None,
                Some("") => Some(None),
                Some(name) => {
                    let folders = documents::list_folders(ctx.db, &ctx.viewer).await?;
                    let f = folders
                        .iter()
                        .find(|f| f.name.eq_ignore_ascii_case(name))
                        .ok_or_else(|| Error::validation(format!("no folder named {name}")))?;
                    Some(Some(f.id))
                }
            };
            let d = documents::update(
                ctx.db,
                &ctx.viewer,
                id,
                UpdateDocument {
                    title: i.title,
                    tags: i.tags,
                    folder_id,
                    ..Default::default()
                },
            )
            .await?;
            Ok(
                json!({"updated": {"id": d.id, "title": d.title, "tags": d.tags, "folder_id": d.folder_id}}),
            )
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}
