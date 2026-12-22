//! Universal inbox: every incoming file is read, classified and filed (or reviewed).

use crate::ai::{self, AiDefaults};
use crate::apps::{self, AppId};
use crate::documents::{self, KINDS, normalize_tags, pdf_text, truncate};
use crate::error::{Error, Result};
use crate::files::{self, FileContent};
use crate::invoices::{self, NewInvoice};
use crate::money;
use crate::new_id;
use crate::photos;
use crate::qrbill::{self, QrBill};
use crate::spaces::{self, Space, Viewer};
use bytes::Bytes;
use chrono::{DateTime, NaiveDate, Utc};
use homy_ai::{Attachment, ExtractRequest};
use homy_storage::Storage;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

/// Job kind that reads and classifies an inbox item.
pub const PROCESS_JOB: &str = "inbox.process";
/// Confidence at or above which a non-money item is filed without review.
pub const AUTO_FILE_CONFIDENCE: f32 = 0.9;
/// Kinds that need payment details confirmed (reviewed unless a QR-bill makes them exact).
pub const MONEY_KINDS: &[&str] = &["invoice", "receipt"];
/// What the reader calls a personal photograph (not paperwork): it can go to Photos.
pub const PHOTO_KIND: &str = "photo";

/// Kinds the reader may answer: the document kinds plus `photo`.
fn read_kinds() -> Vec<&'static str> {
    KINDS.iter().copied().chain([PHOTO_KIND]).collect()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct Money {
    #[serde(default)]
    pub payee: String,
    /// Amount in major units (e.g. 84.50); 0 when unknown.
    #[serde(default)]
    pub amount: f64,
    #[serde(default)]
    pub currency: String,
    /// YYYY-MM-DD or empty.
    #[serde(default)]
    pub due_date: String,
    #[serde(default)]
    pub reference: String,
    #[serde(default)]
    pub iban: String,
}

/// What the model read from the file.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct Extraction {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    /// Document date, YYYY-MM-DD or empty.
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub confidence: f32,
    #[serde(default)]
    pub money: Money,
    /// Payment data comes from a Swiss QR-bill (exact, not guessed).
    #[serde(default)]
    pub qr_bill: bool,
}

impl Extraction {
    pub fn date(&self) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(self.date.trim(), "%Y-%m-%d").ok()
    }
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct InboxItem {
    pub id: Uuid,
    /// `processing`, `review`, `filed`, `dismissed` or `failed`.
    pub status: String,
    /// `app`, `agent` or `email`.
    pub source: String,
    pub note: String,
    pub filename: String,
    pub mime: String,
    pub size_bytes: i64,
    #[schema(value_type = Option<Extraction>)]
    pub extraction: Option<Json<Extraction>>,
    pub confidence: Option<f32>,
    pub suggested_kind: Option<String>,
    pub error: Option<String>,
    /// What the item became: `document` or `invoice`.
    pub filed_as: Option<String>,
    pub filed_id: Option<Uuid>,
    /// Who sent it; the inbox is personal (a supervisor also sees a child's items).
    pub owner_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Default, Serialize, ToSchema)]
pub struct InboxCounts {
    pub processing: i64,
    pub review: i64,
    pub filed: i64,
    pub dismissed: i64,
    pub failed: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InboxPage {
    pub items: Vec<InboxItem>,
    pub counts: InboxCounts,
}

#[derive(Debug, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct InboxQuery {
    /// A status, or `open` (processing, review and failed; the default) or `all`.
    pub status: Option<String>,
    pub limit: Option<i64>,
}

pub struct Incoming {
    pub filename: String,
    pub mime: Option<String>,
    pub bytes: Bytes,
    pub source: String,
    pub note: String,
}

/// Where to file an item. Fields default to what was extracted.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct FileRequest {
    /// `document`, `invoice` (an invoice also files a document of kind `invoice`) or `photo`.
    pub target: String,
    pub title: Option<String>,
    pub kind: Option<String>,
    pub doc_date: Option<NaiveDate>,
    pub tags: Option<Vec<String>>,
    pub folder_id: Option<Uuid>,
    /// Where a document goes: the sender's own space or the Family's (defaults to the sender's
    /// preference). Bills always go to the Family.
    pub space: Option<Space>,
    /// Invoice fields (target `invoice`).
    pub payee: Option<String>,
    pub amount_minor: Option<i64>,
    pub currency: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub reference: Option<String>,
    pub iban: Option<String>,
}

const SELECT: &str = "SELECT i.id, i.status, i.source, i.note, f.filename, f.mime, f.size_bytes, \
     i.extraction, i.confidence, i.suggested_kind, i.error, i.filed_as, i.filed_id, \
     i.owner_id, i.created_at, i.updated_at FROM inbox_items i JOIN files f ON f.id = i.file_id";

pub async fn receive(
    db: &PgPool,
    storage: &Storage,
    household_id: Uuid,
    user_id: Uuid,
    input: Incoming,
) -> Result<InboxItem> {
    if !["app", "agent", "email"].contains(&input.source.as_str()) {
        return Err(Error::validation("source must be app, agent or email"));
    }
    let file_id = files::store(
        db,
        storage,
        household_id,
        Some(user_id),
        Some(user_id),
        &input.filename,
        input.mime.as_deref(),
        input.bytes,
    )
    .await?;
    let id = new_id();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO inbox_items (id, household_id, file_id, source, note, created_by, owner_id)
         VALUES ($1, $2, $3, $4, $5, $6, $6)",
    )
    .bind(id)
    .bind(household_id)
    .bind(file_id)
    .bind(&input.source)
    .bind(input.note.trim())
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    homy_jobs::enqueue(
        &mut *tx,
        homy_jobs::NewJob::new(PROCESS_JOB, json!({ "item_id": id })).household(household_id),
    )
    .await?;
    tx.commit().await?;
    get(db, &Viewer::system(household_id), id).await
}

pub async fn get(db: &PgPool, v: &Viewer, id: Uuid) -> Result<InboxItem> {
    sqlx::query_as::<_, InboxItem>(&format!(
        "{SELECT} WHERE i.id = $1 AND i.household_id = $2 AND {}",
        Viewer::sql("i.owner_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("inbox item"))
}

pub async fn list(db: &PgPool, v: &Viewer, q: InboxQuery) -> Result<InboxPage> {
    let statuses: Vec<String> = match q.status.as_deref().unwrap_or("open") {
        "open" => vec!["processing".into(), "review".into(), "failed".into()],
        "all" => vec![
            "processing".into(),
            "review".into(),
            "failed".into(),
            "filed".into(),
            "dismissed".into(),
        ],
        s => vec![s.to_string()],
    };
    let items = sqlx::query_as::<_, InboxItem>(&format!(
        "{SELECT} WHERE i.household_id = $1 AND i.status = ANY($2) AND {}
         ORDER BY i.created_at DESC LIMIT $3",
        Viewer::sql("i.owner_id", 4)
    ))
    .bind(v.household_id)
    .bind(&statuses)
    .bind(q.limit.unwrap_or(100).clamp(1, 500))
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    let rows: Vec<(String, i64)> = sqlx::query_as(&format!(
        "SELECT status, count(*) FROM inbox_items i WHERE household_id = $1 AND {}
         GROUP BY status",
        Viewer::sql("i.owner_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    let mut counts = InboxCounts::default();
    for (s, n) in rows {
        match s.as_str() {
            "processing" => counts.processing = n,
            "review" => counts.review = n,
            "filed" => counts.filed = n,
            "dismissed" => counts.dismissed = n,
            "failed" => counts.failed = n,
            _ => {}
        }
    }
    Ok(InboxPage { items, counts })
}

pub async fn file_content(
    db: &PgPool,
    storage: &Storage,
    v: &Viewer,
    id: Uuid,
) -> Result<FileContent> {
    spaces::visible_owner(db, v, "inbox_items", id).await?;
    let (file_id,): (Uuid,) =
        sqlx::query_as("SELECT file_id FROM inbox_items WHERE id = $1 AND household_id = $2")
            .bind(id)
            .bind(v.household_id)
            .fetch_one(db)
            .await?;
    files::content(db, storage, v.household_id, file_id).await
}

fn extraction_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "kind": { "type": "string", "enum": read_kinds() },
            "title": { "type": "string", "description": "Short specific title in the document's language, e.g. \"Swisscom – December 2026\"" },
            "date": { "type": "string", "description": "Document date YYYY-MM-DD, or empty" },
            "tags": { "type": "array", "items": { "type": "string" }, "description": "1-5 lowercase tags" },
            "summary": { "type": "string", "description": "One sentence: what this is and what (if anything) the household must do" },
            "text": { "type": "string", "description": "Full transcription of the text" },
            "confidence": { "type": "number", "description": "0-1: how sure you are of kind and key fields" },
            "money": {
                "type": "object",
                "description": "For invoices, bills and receipts; otherwise empty strings and 0",
                "properties": {
                    "payee": { "type": "string" },
                    "amount": { "type": "number", "description": "Total to pay or paid, major units" },
                    "currency": { "type": "string", "description": "ISO 4217, e.g. CHF" },
                    "due_date": { "type": "string", "description": "YYYY-MM-DD or empty" },
                    "reference": { "type": "string", "description": "Payment reference (QR/ESR/SCOR) or invoice number" },
                    "iban": { "type": "string" }
                },
                "required": ["payee", "amount", "currency", "due_date", "reference", "iban"],
                "additionalProperties": false
            }
        },
        "required": ["kind", "title", "date", "tags", "summary", "text", "confidence", "money"],
        "additionalProperties": false
    })
}

const SYSTEM: &str = "You sort a family's incoming paperwork (Switzerland/France, often French, \
    German or English). Classify the file, transcribe it and pull out what the household needs: \
    who it is from, dates and, for bills and receipts, the amount, currency, due date, payment \
    reference and IBAN. Be honest in `confidence`: below 0.6 when the image is blurry or the kind \
    is unclear. A personal photograph (people, places, a moment) rather than paperwork is kind \
    `photo`, with a short title of what it shows.";

async fn set_status(db: &PgPool, id: Uuid, status: &str, error: Option<&str>) -> Result<()> {
    sqlx::query("UPDATE inbox_items SET status = $2, error = $3 WHERE id = $1")
        .bind(id)
        .bind(status)
        .bind(error)
        .execute(db)
        .await?;
    Ok(())
}

/// Overlay exact QR-bill data on whatever the model read.
fn apply_qr(x: &mut Extraction, q: &QrBill, ai_read: bool) {
    x.kind = "invoice".into();
    x.qr_bill = true;
    if !q.creditor.is_empty() {
        x.money.payee = q.creditor.clone();
    }
    if let Some(minor) = q.amount_minor {
        x.money.amount = minor as f64 / 10f64.powi(money::currency_digits(&q.currency) as i32);
    }
    x.money.currency = q.currency.clone();
    x.money.iban = q.iban.clone();
    if !q.reference.is_empty() {
        x.money.reference = q.reference.clone();
    }
    if x.title.trim().is_empty() {
        x.title = q.creditor.clone();
    }
    if x.summary.trim().is_empty() && !q.message.is_empty() {
        x.summary = q.message.clone();
    }
    x.confidence = if ai_read { x.confidence.max(0.95) } else { 1.0 };
}

/// Ask the household's model to read the file. `Ok(None)` when the file can't be sent.
async fn read_with_ai(
    provider: &dyn homy_ai::AiProvider,
    f: &FileContent,
) -> Result<std::result::Result<(Extraction, homy_ai::Usage), String>> {
    let mut attachments = Vec::new();
    let mut instructions = format!("File name: {}\n", f.filename);
    if f.mime == "application/pdf" {
        let text = pdf_text(f.bytes.clone()).await;
        if text.trim().chars().count() >= 50 {
            instructions.push_str(&format!(
                "The PDF's text layer follows; copy it into `text`.\n\n{}",
                truncate(text.trim(), 30_000)
            ));
        } else {
            attachments.push(Attachment::new(f.bytes.to_vec(), f.mime.clone()));
        }
    } else if f.mime.starts_with("image/") && !crate::heif::is_heif(&f.mime) {
        attachments.push(Attachment::new(f.bytes.to_vec(), f.mime.clone()));
    } else if f.mime.starts_with("text/") {
        instructions.push_str(truncate(&String::from_utf8_lossy(&f.bytes), 30_000));
    } else {
        return Ok(Err("This file type can't be read automatically.".into()));
    }
    let request = ExtractRequest {
        system: SYSTEM.into(),
        instructions,
        schema: extraction_schema(),
        attachments,
    };
    match provider.extract(&request).await {
        Ok(out) => {
            let mut x: Extraction = serde_json::from_value(out.value)
                .map_err(|e| Error::internal(format!("unexpected AI output: {e}")))?;
            if !read_kinds().contains(&x.kind.as_str()) {
                x.kind = "other".into();
            }
            x.tags = normalize_tags(std::mem::take(&mut x.tags).into_iter().take(5));
            x.confidence = x.confidence.clamp(0.0, 1.0);
            x.money.currency = x.money.currency.trim().to_uppercase();
            Ok(Ok((x, out.usage)))
        }
        Err(homy_ai::AiError::Unsupported(m)) => Ok(Err(m)),
        Err(e) => Err(ai::ai_error(e)),
    }
}

/// Read and classify an item; file it automatically when confident. Returns `Err` for retryable
/// provider failures (the job retries).
pub async fn process(
    db: &PgPool,
    storage: &Storage,
    defaults: &AiDefaults,
    id: Uuid,
) -> Result<()> {
    let row: Option<(Uuid, Uuid, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT household_id, file_id, status, created_by FROM inbox_items WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some((household_id, file_id, status, uploader)) = row else {
        return Ok(());
    };
    if status != "processing" {
        return Ok(());
    }
    let f = files::content(db, storage, household_id, file_id).await?;
    // HEIC (iPhone photos) is read as the JPEG it converts to.
    let f = if crate::heif::is_heif(&f.mime) {
        let bytes = f.bytes.clone();
        match tokio::task::spawn_blocking(move || crate::heif::to_jpeg(&bytes))
            .await
            .map_err(Error::internal)?
        {
            Ok(jpeg) => FileContent {
                bytes: Bytes::from(jpeg),
                mime: "image/jpeg".into(),
                ..f
            },
            Err(e) => {
                tracing::warn!(item = %id, "{e}");
                f
            }
        }
    } else {
        f
    };

    // A Swiss QR-bill gives exact payment data, with or without AI.
    let qr = if f.mime.starts_with("image/") {
        let bytes = f.bytes.clone();
        tokio::task::spawn_blocking(move || qrbill::decode_image(&bytes))
            .await
            .ok()
            .flatten()
    } else {
        None
    };

    let mut provider = ai::provider_if_ready(db, household_id, defaults).await?;
    let mut note: Option<String> = None;
    // Reading counts as a scan for the uploader, within their monthly limit.
    if provider.is_some()
        && let Some(b) = ai::blocked(db, household_id, uploader, ai::UsageKind::Scan).await?
    {
        provider = None;
        note = Some(b.message());
    }
    let mut x = match &provider {
        Some(p) => match read_with_ai(p.as_ref(), &f).await {
            Ok(Ok((x, usage))) => {
                ai::record(db, household_id, uploader, ai::UsageKind::Scan, 1, usage).await?;
                Some(x)
            }
            Ok(Err(msg)) => {
                note = Some(msg);
                None
            }
            // With a QR-bill in hand, a provider outage is not worth a retry.
            Err(e) if qr.is_some() => {
                tracing::warn!(item = %id, "AI read failed, using the QR-bill only: {e}");
                None
            }
            Err(e) => return Err(e),
        },
        None => None,
    };
    if let Some(q) = &qr {
        let ai_read = x.is_some();
        let e = x.get_or_insert_with(Extraction::default);
        apply_qr(e, q, ai_read);
    }
    let Some(x) = x else {
        return set_status(db, id, "review", note.as_deref()).await;
    };

    sqlx::query(
        "UPDATE inbox_items SET status = 'review', error = NULL, extraction = $2,
                confidence = $3, suggested_kind = $4
         WHERE id = $1",
    )
    .bind(id)
    .bind(Json(&x))
    .bind(x.confidence)
    .bind(&x.kind)
    .execute(db)
    .await?;

    // Auto-file only into apps that are on: a QR bill becomes a bill (or a document when
    // Invoices is off); a confident non-money document goes to Documents.
    let apps = apps::enabled(db, household_id).await?;
    let is_qr_bill =
        qr.as_ref().is_some_and(|q| q.amount_minor.is_some()) && !x.money.payee.is_empty();
    let confident = x.confidence >= AUTO_FILE_CONFIDENCE;
    let confident_photo = confident
        && x.kind == PHOTO_KIND
        && !is_qr_bill
        && photos::IMAGE_TYPES.contains(&f.mime.as_str());
    let confident_document =
        confident && !MONEY_KINDS.contains(&x.kind.as_str()) && x.kind != PHOTO_KIND;
    let target = if is_qr_bill && apps.contains(AppId::Invoices) {
        Some("invoice")
    } else if confident_photo && apps.contains(AppId::Photos) {
        Some("photo")
    } else if (is_qr_bill || confident_document) && apps.contains(AppId::Documents) {
        Some("document")
    } else {
        None
    };
    if let Some(target) = target {
        file(
            db,
            &Viewer::system(household_id),
            id,
            FileRequest {
                target: target.into(),
                ..FileRequest::default()
            },
        )
        .await?;
    }
    Ok(())
}

pub async fn mark_failed(db: &PgPool, id: Uuid, error: &str) -> Result<()> {
    set_status(db, id, "failed", Some(error)).await
}

/// File an item into a module. Fields left out default to the extraction.
pub async fn file(db: &PgPool, v: &Viewer, id: Uuid, req: FileRequest) -> Result<InboxItem> {
    let (household_id, user_id) = (v.household_id, v.user_id);
    let sender = spaces::visible_owner(db, v, "inbox_items", id).await?;
    let row: (Uuid, String, Option<Json<Extraction>>, String, String) = sqlx::query_as(
        "SELECT i.file_id, i.status, i.extraction, f.filename, f.mime
         FROM inbox_items i JOIN files f ON f.id = i.file_id
         WHERE i.id = $1 AND i.household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .fetch_one(db)
    .await?;
    let (file_id, status, extraction, filename, mime) = row;
    if status == "filed" {
        return Err(Error::Conflict("this item is already filed".into()));
    }
    if req.target == "photo" {
        return file_photo(db, v, id, sender, file_id, &mime, req.space).await;
    }
    let x = extraction.map(|j| j.0).unwrap_or_default();
    let as_invoice = match req.target.as_str() {
        "document" => false,
        "invoice" => true,
        other => return Err(Error::validation(format!("cannot file as {other}"))),
    };
    // Bills keep their file as a (core) document row; filing a plain document needs Documents.
    let apps = apps::enabled(db, household_id).await?;
    let app = if as_invoice {
        AppId::Invoices
    } else {
        AppId::Documents
    };
    if !apps.contains(app) {
        return Err(Error::Conflict(format!(
            "the {} app is turned off",
            app.as_str()
        )));
    }
    let kind = if as_invoice {
        "invoice".to_string()
    } else {
        req.kind
            .clone()
            .or_else(|| Some(x.kind.clone()).filter(|k| KINDS.contains(&k.as_str())))
            .unwrap_or_else(|| "other".into())
    };
    if !KINDS.contains(&kind.as_str()) {
        return Err(Error::validation(format!("unknown kind {kind}")));
    }
    let title = req
        .title
        .clone()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .or_else(|| Some(x.title.trim().to_string()).filter(|t| !t.is_empty()))
        .unwrap_or_else(|| documents::title_from_filename(&filename));
    let tags = normalize_tags(req.tags.clone().unwrap_or_else(|| x.tags.clone()));
    let date = req.doc_date.or_else(|| x.date());
    // Bills are household-wide; a document goes where asked, else where the sender prefers.
    let space = if as_invoice {
        Space::Family
    } else {
        match req.space {
            Some(s) => s,
            None => spaces::default_space(db, sender.or(user_id)).await?,
        }
    };
    let (owner, awaiting) = if as_invoice {
        (None, false)
    } else {
        spaces::place(db, household_id, sender.or(user_id), space).await?
    };
    if let Some(folder) = req.folder_id
        && spaces::visible_owner(db, v, "folders", folder)
            .await
            .is_err()
    {
        return Err(Error::validation("folder does not exist"));
    }
    let notes = x.summary.trim().to_string();

    // Resolve the invoice before writing anything, so validation errors leave no trace.
    let invoice = if as_invoice {
        let payee = req
            .payee
            .clone()
            .filter(|p| !p.trim().is_empty())
            .or_else(|| Some(x.money.payee.clone()).filter(|p| !p.trim().is_empty()))
            .ok_or_else(|| Error::validation("an invoice needs a payee"))?;
        let currency = match req
            .currency
            .clone()
            .or_else(|| Some(x.money.currency.clone()).filter(|c| !c.is_empty()))
        {
            Some(c) => money::currency(&c)?,
            None => {
                let (c,): (String,) =
                    sqlx::query_as("SELECT currency FROM households WHERE id = $1")
                        .bind(household_id)
                        .fetch_one(db)
                        .await?;
                c
            }
        };
        let amount_minor = req
            .amount_minor
            .unwrap_or_else(|| money::from_major(x.money.amount, &currency));
        if amount_minor < 0 {
            return Err(Error::validation("amount cannot be negative"));
        }
        let due = req
            .due_date
            .or_else(|| NaiveDate::parse_from_str(x.money.due_date.trim(), "%Y-%m-%d").ok());
        Some((
            currency,
            NewInvoice {
                payee,
                amount_minor,
                currency: None,
                issue_date: date,
                due_date: due,
                reference: req
                    .reference
                    .clone()
                    .unwrap_or_else(|| x.money.reference.clone()),
                iban: req.iban.clone().unwrap_or_else(|| x.money.iban.clone()),
                notes: notes.clone(),
                document_id: None,
            },
        ))
    } else {
        None
    };

    let doc_id = new_id();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO documents (id, household_id, file_id, folder_id, title, kind, doc_date, notes,
                                tags, content_text, created_by, owner_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(doc_id)
    .bind(household_id)
    .bind(file_id)
    .bind(req.folder_id)
    .bind(&title)
    .bind(&kind)
    .bind(date)
    .bind(&notes)
    .bind(&tags)
    .bind(&x.text)
    .bind(user_id.or(sender))
    .bind(owner)
    .execute(&mut *tx)
    .await?;
    // The file follows the document into its space.
    sqlx::query("UPDATE files SET owner_id = $2 WHERE id = $1")
        .bind(file_id)
        .bind(owner)
        .execute(&mut *tx)
        .await?;
    let (filed_as, filed_id) = match invoice {
        Some((currency, mut inv)) => {
            inv.document_id = Some(doc_id);
            let inv_id = invoices::insert(&mut *tx, household_id, user_id, &currency, &inv).await?;
            ("invoice", inv_id)
        }
        None => ("document", doc_id),
    };
    sqlx::query(
        "UPDATE inbox_items SET status = 'filed', filed_as = $2, filed_id = $3, error = NULL
         WHERE id = $1",
    )
    .bind(id)
    .bind(filed_as)
    .bind(filed_id)
    .execute(&mut *tx)
    .await?;
    // Index for the text layer and embeddings; metadata is already set so no AI call is needed.
    homy_jobs::enqueue(
        &mut *tx,
        homy_jobs::NewJob::new(documents::INDEX_JOB, json!({ "document_id": doc_id }))
            .household(household_id),
    )
    .await?;
    tx.commit().await?;
    spaces::set_awaiting(db, "documents", doc_id, awaiting).await?;
    get(db, v, id).await
}

/// File an image into Photos, in the space asked for or the sender's default.
async fn file_photo(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    sender: Option<Uuid>,
    file_id: Uuid,
    mime: &str,
    space: Option<Space>,
) -> Result<InboxItem> {
    let household_id = v.household_id;
    if !apps::enabled(db, household_id)
        .await?
        .contains(AppId::Photos)
    {
        return Err(Error::Conflict("the photos app is turned off".into()));
    }
    if !photos::IMAGE_TYPES.contains(&mime) {
        return Err(Error::validation(
            "only JPEG, PNG, WebP or HEIC images can go to Photos",
        ));
    }
    let member = sender.or(v.user_id);
    let space = match space {
        Some(s) => s,
        None => spaces::default_space(db, member).await?,
    };
    let (owner, awaiting) = spaces::place(db, household_id, member, space).await?;
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE files SET owner_id = $2 WHERE id = $1")
        .bind(file_id)
        .bind(owner)
        .execute(&mut *tx)
        .await?;
    let photo_id = photos::insert(&mut tx, household_id, file_id, owner, member).await?;
    sqlx::query(
        "UPDATE inbox_items SET status = 'filed', filed_as = 'photo', filed_id = $2, error = NULL
         WHERE id = $1",
    )
    .bind(id)
    .bind(photo_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    spaces::set_awaiting(db, "photos", photo_id, awaiting).await?;
    get(db, v, id).await
}

pub async fn dismiss(db: &PgPool, v: &Viewer, id: Uuid) -> Result<InboxItem> {
    let item = get(db, v, id).await?;
    if item.status == "filed" {
        return Err(Error::Conflict("this item is already filed".into()));
    }
    set_status(db, id, "dismissed", None).await?;
    get(db, v, id).await
}

pub async fn retry(db: &PgPool, v: &Viewer, id: Uuid) -> Result<InboxItem> {
    let household_id = v.household_id;
    let item = get(db, v, id).await?;
    if item.status == "filed" {
        return Err(Error::Conflict("this item is already filed".into()));
    }
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE inbox_items SET status = 'processing', error = NULL WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    homy_jobs::enqueue(
        &mut *tx,
        homy_jobs::NewJob::new(PROCESS_JOB, json!({ "item_id": id })).household(household_id),
    )
    .await?;
    tx.commit().await?;
    get(db, v, id).await
}

/// Delete an item; the file stays if a filed document uses it.
pub async fn delete(db: &PgPool, storage: &Storage, v: &Viewer, id: Uuid) -> Result<()> {
    spaces::visible_owner(db, v, "inbox_items", id).await?;
    let row: Option<(Uuid,)> = sqlx::query_as(
        "DELETE FROM inbox_items WHERE id = $1 AND household_id = $2 RETURNING file_id",
    )
    .bind(id)
    .bind(v.household_id)
    .fetch_optional(db)
    .await?;
    let (file_id,) = row.ok_or_else(|| Error::not_found("inbox item"))?;
    files::release(db, storage, file_id).await
}
