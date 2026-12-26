//! Assistant tools of the Documents app.

use crate::assistant::{ToolCtx, obj, parse, parse_id, spec};
use crate::documents::entries::{self, Entry, Target};
use crate::documents::translations::{self, TranslateDocument};
use crate::documents::{self, UpdateDocument};
use crate::error::{Error, Result};
use crate::money;
use crate::reader::truncate;
use chrono::NaiveDate;
use homy_ai::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &[
    "update_document",
    "translate_document",
    "add_document_entry",
    "dismiss_document_entry",
];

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
            "translate_document",
            "Translate a document's whole text and keep the translation beside it, for the member \
             to read there. A translation already made comes back at once, in parts when it is \
             long (pass `offset` for the next one). A new one takes a while: say it is being \
             made and will be in the document, don't call again to wait for it. To answer a \
             question about a document in another language, use read_document instead.",
            obj(
                json!({
                    "id": {"type": "string"},
                    "language": {"type": "string", "enum": translations::LANGUAGES.iter().map(|(c, _)| *c).collect::<Vec<_>>()},
                    "offset": {"type": "integer", "minimum": 0, "description": "Character to start from"}
                }),
                &["id", "language"],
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
        spec(
            "document_entries",
            "What a document gave in other apps (bills, expenses, subscriptions, appointments) and \
             what it could still give: suggestions read from it, ready to add with \
             add_document_entry. A document can suggest several subscriptions or appointments, \
             each with its own key (e.g. \"event:1\"). Amounts are in minor units (cents).",
            obj(json!({"id": {"type": "string"}}), &["id"]),
        ),
        spec(
            "add_document_entry",
            "Add the entry a document suggests (see document_entries): a bill, an expense (attached \
             to its bank transaction when one matches), a subscription or an appointment. Fields \
             left out keep the suggestion's values; only change what the member corrected. Ask \
             before adding unless the member asked for it.",
            obj(
                json!({
                    "id": {"type": "string", "description": "The document"},
                    "target": {"type": "string", "enum": ["bill", "expense", "subscription", "event"]},
                    "key": {"type": "string", "description": "Which suggestion, from document_entries (e.g. \"event:1\"); the first of the target when left out"},
                    "title": {"type": "string", "description": "Payee (bill, expense), name (subscription) or title (event)"},
                    "amount": {"type": "number", "description": "In major units, e.g. 84.50"},
                    "date": {"type": "string", "description": "YYYY-MM-DD: due date (bill), day paid (expense), first payment (subscription) or day (event)"},
                    "time": {"type": "string", "description": "Event only: HH:MM in the member's time zone, or empty for the whole day"},
                    "location": {"type": "string", "description": "Event only"},
                    "account": {"type": "string", "description": "Expense only: account name, for a new expense"},
                    "new_expense": {"type": "boolean", "description": "Expense only: add a new transaction rather than attach to the matching one"}
                }),
                &["id", "target"],
            ),
        ),
        spec(
            "dismiss_document_entry",
            "Stop suggesting an entry for a document (the member said it isn't needed).",
            obj(
                json!({
                    "id": {"type": "string"},
                    "target": {"type": "string", "enum": ["bill", "expense", "subscription", "event"]},
                    "key": {"type": "string", "description": "Which suggestion (e.g. \"event:1\"); every suggestion of the target when left out"}
                }),
                &["id", "target"],
            ),
        ),
    ]
}

#[derive(Deserialize)]
struct EntriesInput {
    id: String,
}

#[derive(Deserialize)]
struct TargetInput {
    id: String,
    target: String,
    #[serde(default)]
    key: Option<String>,
}

#[derive(Deserialize)]
struct AddEntryInput {
    id: String,
    target: String,
    #[serde(default)]
    key: Option<String>,
    title: Option<String>,
    amount: Option<f64>,
    date: Option<String>,
    time: Option<String>,
    location: Option<String>,
    account: Option<String>,
    #[serde(default)]
    new_expense: bool,
}

/// The suggestion with the member's corrections.
async fn corrected(ctx: &ToolCtx<'_>, mut e: Entry, i: &AddEntryInput) -> Result<Entry> {
    let date = match i.date.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => Some(
            NaiveDate::parse_from_str(d, "%Y-%m-%d")
                .map_err(|_| Error::validation("date is YYYY-MM-DD"))?,
        ),
        None => None,
    };
    let title = i.title.as_deref().map(str::trim).filter(|t| !t.is_empty());
    let minor = |currency: &str| i.amount.map(|a| money::from_major(a, currency));
    match &mut e {
        Entry::Bill(b) => {
            if let Some(t) = title {
                b.payee = t.into();
            }
            if let Some(m) = minor(&b.currency) {
                b.amount_minor = m;
            }
            if date.is_some() {
                b.due_date = date;
            }
        }
        Entry::Expense(x) => {
            if let Some(t) = title {
                x.payee = t.into();
            }
            if let Some(m) = minor(&x.currency) {
                x.amount_minor = m;
            }
            if let Some(d) = date {
                x.booked_on = d;
            }
            if i.new_expense || i.amount.is_some() {
                x.transaction_id = None;
            }
            if let Some(name) = i
                .account
                .as_deref()
                .map(str::trim)
                .filter(|n| !n.is_empty())
            {
                // Only an account the member sees: the Family's or their own.
                let (id, currency): (uuid::Uuid, String) = sqlx::query_as(&format!(
                    "SELECT id, currency FROM accounts
                     WHERE household_id = $1 AND lower(name) = lower($2) AND NOT archived
                       AND {}",
                    crate::spaces::Viewer::sql("space_id", 3)
                ))
                .bind(ctx.household_id)
                .bind(name)
                .bind(ctx.viewer.bind())
                .fetch_optional(ctx.db)
                .await?
                .ok_or_else(|| Error::validation(format!("no account named {name}")))?;
                x.account_id = Some(id);
                x.currency = currency;
                x.transaction_id = None;
            }
        }
        Entry::Subscription(s) => {
            if let Some(t) = title {
                s.name = t.into();
            }
            if let Some(m) = minor(&s.currency) {
                s.amount_minor = m;
            }
            if date.is_some() {
                s.anchor_date = date;
            }
        }
        Entry::Event(ev) => {
            if let Some(t) = title {
                ev.title = t.into();
            }
            if let Some(d) = date {
                ev.date = d;
            }
            if let Some(t) = i.time.as_deref() {
                ev.time = Some(t.trim().to_string()).filter(|t| !t.is_empty());
            }
            if let Some(l) = &i.location {
                ev.location = l.trim().into();
            }
            // The letter's time is the member's local time.
            ev.tz = Some(ctx.tz.name().to_string());
        }
    }
    Ok(e)
}

fn link_json(l: &entries::Link) -> Value {
    json!({
        "target": l.target, "id": l.id, "title": l.title, "amount_minor": l.amount_minor,
        "currency": l.currency, "date": l.date,
    })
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
struct TranslateInput {
    id: String,
    language: String,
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
                ctx.models,
            )
            .await?;
            Ok(json!({"documents": page.items.iter().map(|d| json!({
                "id": d.id, "title": d.title, "kind": d.kind, "date": d.doc_date, "tags": d.tags,
                "private": !ctx.viewer.is_family(d.space_id), "passage": d.snippet, "page": d.page,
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
        "translate_document" => {
            let i: TranslateInput = parse(input)?;
            let id = parse_id(&i.id)?;
            let title = documents::get_document(ctx.db, &ctx.viewer, id)
                .await?
                .title;
            let t = translations::translate(
                ctx.db,
                ctx.ai,
                ctx.models,
                &ctx.viewer,
                id,
                TranslateDocument {
                    lang: i.language,
                    again: false,
                },
            )
            .await?;
            let document = json!({"id": id, "title": title});
            if t.info.status != "ready" {
                return Ok(json!({
                    "document": document,
                    "language": t.info.lang,
                    "status": "being translated: the member finds it in the document",
                }));
            }
            let offset = i.offset.unwrap_or(0);
            let rest: String = t.text.chars().skip(offset).collect();
            let part = truncate(&rest, READ_CHARS).to_string();
            let read = part.chars().count();
            let more = rest.chars().count() > read;
            Ok(json!({
                "document": document,
                "language": t.info.lang,
                "status": "ready",
                "out_of_date": t.info.outdated,
                "beginning_only": t.info.cut,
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
        "document_entries" => {
            let i: EntriesInput = parse(input)?;
            let id = parse_id(&i.id)?;
            let d = documents::get_document(ctx.db, &ctx.viewer, id).await?;
            let e = entries::list(ctx.db, &ctx.viewer, id).await?;
            Ok(json!({
                "document": {"id": d.id, "title": d.title, "kind": d.kind},
                "links": e.links.iter().map(link_json).collect::<Vec<_>>(),
                "suggestions": e.suggestions,
            }))
        }
        "add_document_entry" => {
            let i: AddEntryInput = parse(input)?;
            let id = parse_id(&i.id)?;
            let target = Target::parse(&i.target)?;
            let d = documents::get_document(ctx.db, &ctx.viewer, id).await?;
            let suggestion = entries::list(ctx.db, &ctx.viewer, id)
                .await?
                .suggestions
                .into_iter()
                .find(|e| {
                    e.target() == target
                        && i.key.as_deref().is_none_or(|k| k.trim().is_empty() || e.key() == k.trim())
                })
                .ok_or_else(|| {
                    Error::validation(format!(
                        "this document suggests no {} (already added, dismissed, or not read as one)",
                        target.as_str()
                    ))
                })?;
            let entry = corrected(ctx, suggestion, &i).await?;
            let link = entries::create(ctx.db, &ctx.viewer, id, entry).await?;
            Ok(json!({
                "created": link_json(&link),
                "document": {"id": d.id, "title": d.title},
            }))
        }
        "dismiss_document_entry" => {
            let i: TargetInput = parse(input)?;
            let id = parse_id(&i.id)?;
            let key = i.key.as_deref().map(str::trim).filter(|k| !k.is_empty());
            entries::dismiss(ctx.db, &ctx.viewer, id, Target::parse(&i.target)?, key).await?;
            Ok(json!({"dismissed": key.unwrap_or(&i.target)}))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}
