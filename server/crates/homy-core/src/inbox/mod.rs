//! The Inbox: what arrives in the household and waits for a member's answer. This file has the
//! incoming files, which are read, classified, then accepted or rejected; [`feed`] lists them with
//! everything else that waits.

pub mod feed;
pub mod invitations;
pub mod notices;

use crate::ai::AiDefaults;
use crate::apps::{self, AppId};
use crate::documents::{self, KINDS, normalize_tags};
use crate::error::{Error, Result};
use crate::files::{self, FileContent};
use crate::invoices::{self, NewInvoice};
use crate::models::Models;
use crate::money;
use crate::new_id;
use crate::photos;
use crate::reader::{MIN_TEXT, Options, Reader};
use crate::spaces::{self, Space, Viewer};
use crate::storage::Stores;
use bytes::Bytes;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::types::Json;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

/// Job kind that reads and classifies an inbox item.
pub const PROCESS_JOB: &str = "inbox.process";
pub use crate::reader::{Extraction, Missing, Money, PHOTO_KIND};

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
    /// How sure Homy is of what it read, from 0 (not recognized) to 100.
    #[sqlx(skip)]
    pub score: u8,
    /// What it didn't find, which lowers the score.
    #[sqlx(skip)]
    pub missing: Vec<Missing>,
    /// What the member changed; used when the item is accepted.
    #[schema(value_type = Option<FileRequest>)]
    pub edits: Option<Json<FileRequest>>,
    /// Homy accepted it by itself, as the member's threshold lets it.
    pub accepted_by_homy: bool,
    pub suggested_kind: Option<String>,
    pub error: Option<String>,
    /// What the item became: `document` or `invoice`.
    pub filed_as: Option<String>,
    pub filed_id: Option<Uuid>,
    /// Who sent it; the inbox is personal (a supervisor also sees a child's items).
    pub space_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl InboxItem {
    fn scored(mut self) -> Self {
        if let Some(x) = &self.extraction {
            (self.score, self.missing) = x.score();
        }
        self
    }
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

/// Where to file an item. Fields default to what the member saved, then to what was extracted.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct FileRequest {
    /// `document`, `invoice` (an invoice also files a document of kind `invoice`) or `photo`.
    /// Left out, the item goes where it belongs.
    pub target: Option<String>,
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

impl FileRequest {
    /// This request, with what it leaves out taken from `saved`.
    fn or(self, saved: FileRequest) -> FileRequest {
        FileRequest {
            target: self.target.or(saved.target),
            title: self.title.or(saved.title),
            kind: self.kind.or(saved.kind),
            doc_date: self.doc_date.or(saved.doc_date),
            tags: self.tags.or(saved.tags),
            folder_id: self.folder_id.or(saved.folder_id),
            space: self.space.or(saved.space),
            payee: self.payee.or(saved.payee),
            amount_minor: self.amount_minor.or(saved.amount_minor),
            currency: self.currency.or(saved.currency),
            due_date: self.due_date.or(saved.due_date),
            reference: self.reference.or(saved.reference),
            iban: self.iban.or(saved.iban),
        }
    }
}

/// Where an item belongs: a bill whose amount and payee are known goes to the bills to pay, a
/// photo to Photos, and so does a picture that nobody could read; anything else (a receipt too: it is paid) to Documents.
fn place(
    req: &FileRequest,
    x: &Extraction,
    mime: &str,
    apps: apps::AppSet,
) -> Result<&'static str> {
    let kind = req.kind.as_deref().unwrap_or(&x.kind);
    let payee = req.payee.as_deref().unwrap_or(&x.money.payee);
    let amount = req.amount_minor.is_some_and(|a| a > 0) || x.money.amount > 0.0;
    if kind == "invoice" && amount && !payee.trim().is_empty() && apps.contains(AppId::Money) {
        Ok("invoice")
    } else if (kind == PHOTO_KIND || kind.is_empty())
        && photos::IMAGE_TYPES.contains(&mime)
        && apps.contains(AppId::Photos)
    {
        Ok("photo")
    } else if apps.contains(AppId::Documents) {
        Ok("document")
    } else {
        Err(Error::Conflict("the documents app is turned off".into()))
    }
}

/// A member's own choices for their Inbox.
#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow, ToSchema)]
pub struct InboxSettings {
    /// Documents at or above this confidence (1 to 100) are accepted without the member; `null`
    /// lets every document wait.
    pub accept_from: Option<i16>,
}

pub async fn settings(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<InboxSettings> {
    Ok(sqlx::query_as(
        "SELECT inbox_accept_from AS accept_from FROM household_members
         WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .unwrap_or_default())
}

pub async fn set_settings(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    s: InboxSettings,
) -> Result<InboxSettings> {
    if s.accept_from.is_some_and(|n| !(1..=100).contains(&n)) {
        return Err(Error::validation("the confidence is 1 to 100"));
    }
    sqlx::query(
        "UPDATE household_members SET inbox_accept_from = $3
         WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .bind(s.accept_from)
    .execute(db)
    .await?;
    Ok(s)
}

const SELECT: &str = "SELECT i.id, i.status, i.source, i.note, f.filename, f.mime, f.size_bytes, \
     i.extraction, i.confidence, i.edits, i.accepted_by_homy, i.suggested_kind, i.error, i.filed_as, i.filed_id, \
     i.space_id, i.created_at, i.updated_at FROM inbox_items i JOIN files f ON f.id = i.file_id";

pub async fn receive(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    user_id: Uuid,
    input: Incoming,
) -> Result<InboxItem> {
    if !["app", "agent", "email"].contains(&input.source.as_str()) {
        return Err(Error::validation("source must be app, agent or email"));
    }
    let space = crate::spaces::personal_of(db, household_id, user_id).await?;
    let file_id = files::store(
        db,
        storage,
        household_id,
        Some(user_id),
        space,
        &input.filename,
        input.mime.as_deref(),
        input.bytes,
    )
    .await?;
    let id = new_id();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO inbox_items (id, household_id, file_id, source, note, created_by, space_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(household_id)
    .bind(file_id)
    .bind(&input.source)
    .bind(input.note.trim())
    .bind(user_id)
    .bind(space)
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
        Viewer::sql("i.space_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .map(InboxItem::scored)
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
        Viewer::sql("i.space_id", 4)
    ))
    .bind(v.household_id)
    .bind(&statuses)
    .bind(q.limit.unwrap_or(100).clamp(1, 500))
    .bind(v.bind_list())
    .fetch_all(db)
    .await?;
    let rows: Vec<(String, i64)> = sqlx::query_as(&format!(
        "SELECT status, count(*) FROM inbox_items i WHERE household_id = $1 AND {}
         GROUP BY status",
        Viewer::sql("i.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind_list())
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
    Ok(InboxPage {
        items: items.into_iter().map(InboxItem::scored).collect(),
        counts,
    })
}

pub async fn file_content(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    id: Uuid,
) -> Result<FileContent> {
    spaces::visible_space(db, v, "inbox_items", id).await?;
    let (file_id,): (Uuid,) =
        sqlx::query_as("SELECT file_id FROM inbox_items WHERE id = $1 AND household_id = $2")
            .bind(id)
            .bind(v.household_id)
            .fetch_one(db)
            .await?;
    files::content(db, storage, v.household_id, file_id).await
}

async fn set_status(db: &PgPool, id: Uuid, status: &str, error: Option<&str>) -> Result<()> {
    sqlx::query(
        "UPDATE inbox_items SET status = $2, error = $3, accepted_by_homy = false WHERE id = $1",
    )
    .bind(id)
    .bind(status)
    .bind(error)
    .execute(db)
    .await?;
    Ok(())
}

/// Read and classify an item; file it automatically when confident. Returns `Err` for retryable
/// provider failures (the job retries).
pub async fn process(
    db: &PgPool,
    storage: &Stores,
    defaults: &AiDefaults,
    models: &Models,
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
    let mime = f.mime.clone();
    let original = (f.bytes.clone(), f.filename.clone());
    let reading = Reader {
        db,
        defaults,
        models,
        household_id,
        uploader,
    }
    .read(
        f,
        Options {
            classify: true,
            known_text: None,
        },
    )
    .await?;
    let note = reading.note.clone();
    // A photo of paperwork (the AI says it isn't a photo, or without AI it has text) becomes a
    // scanned PDF, when Documents is on and the page's outline is found.
    // The sender's choices: scanning, and whether their items may be filed on their own.
    let prefs = match uploader {
        Some(u) => documents::settings::preferences(db, household_id, u).await?,
        None => documents::settings::DocumentPreferences::default(),
    };
    let scan_mode = match prefs.scan_mode {
        Some(m) => m,
        None => documents::settings::get(db, household_id).await?.scan_mode,
    };
    let paperwork = match &reading.extraction {
        Some(x) => x.kind != PHOTO_KIND,
        None => reading.text().chars().count() >= MIN_TEXT,
    };
    if paperwork
        && prefs.auto_crop
        && photos::IMAGE_TYPES.contains(&mime.as_str())
        && apps::enabled(db, household_id)
            .await?
            .contains(AppId::Documents)
    {
        let (bytes, filename) = original;
        scan_photo(
            db,
            storage,
            id,
            household_id,
            file_id,
            bytes,
            &mime,
            &filename,
            scan_mode,
        )
        .await?;
    }
    // Without AI (or a QR-bill) there is nothing to suggest; the text read on this server is read
    // again once the item is filed.
    let Some(x) = reading.extraction else {
        return set_status(db, id, "review", note.as_deref()).await;
    };

    // Accepted without the member only when they said from which confidence. What simple rules
    // guessed and a bill without its amount or payee always wait.
    let from = match uploader {
        Some(u) => settings(db, household_id, u).await?.accept_from,
        None => None,
    };
    let (score, missing) = x.score();
    let unpayable = missing.contains(&Missing::Amount) || missing.contains(&Missing::Payee);
    let accepts = !x.guessed && !unpayable && from.is_some_and(|from| i16::from(score) >= from);
    // Still being read until it is filed, and marked before: a page that looks in between never sees
    // it waiting, nor finds it nowhere.
    sqlx::query(
        "UPDATE inbox_items SET status = $5, error = NULL, extraction = $2,
                confidence = $3, suggested_kind = $4, accepted_by_homy = $6
         WHERE id = $1",
    )
    .bind(id)
    .bind(Json(&x))
    .bind(x.confidence)
    .bind(Some(&x.kind).filter(|k| !k.is_empty()))
    .bind(if accepts { "processing" } else { "review" })
    .bind(accepts)
    .execute(db)
    .await?;
    if !accepts {
        return Ok(());
    }
    let system = Viewer::system(household_id);
    match file(db, &system, id, FileRequest::default()).await {
        Ok(_) => Ok(()),
        // Its app is off, or it was answered meanwhile: then it is the member's.
        Err(Error::Conflict(_) | Error::Validation(_)) => {
            sqlx::query(
                "UPDATE inbox_items SET accepted_by_homy = false,
                        status = CASE status WHEN 'processing' THEN 'review' ELSE status END
                 WHERE id = $1",
            )
            .bind(id)
            .execute(db)
            .await?;
            Ok(())
        }
        Err(e) => Err(e),
    }
}

/// Replace an item's photo with a scanned PDF of the page in it. Without a page outline the photo
/// stays.
#[allow(clippy::too_many_arguments)]
async fn scan_photo(
    db: &PgPool,
    storage: &Stores,
    id: Uuid,
    household_id: Uuid,
    file_id: Uuid,
    bytes: Bytes,
    mime: &str,
    filename: &str,
    mode: crate::scan::Mode,
) -> Result<()> {
    let m = mime.to_string();
    let pdf = tokio::task::spawn_blocking(move || {
        crate::documents::scans::photo_to_pdf(&bytes, &m, mode)
    })
    .await
    .map_err(Error::internal)?;
    let Some(pdf) = pdf else {
        return Ok(());
    };
    let (created_by, owner): (Option<Uuid>, Uuid) =
        sqlx::query_as("SELECT created_by, space_id FROM inbox_items WHERE id = $1")
            .bind(id)
            .fetch_one(db)
            .await?;
    let stem = filename.rsplit_once('.').map_or(filename, |(s, _)| s);
    let pdf_mime = "application/pdf";
    let new_file = files::store(
        db,
        storage,
        household_id,
        created_by,
        owner,
        &format!("{stem}.pdf"),
        Some(pdf_mime),
        Bytes::from(pdf),
    )
    .await?;
    sqlx::query("UPDATE inbox_items SET file_id = $2 WHERE id = $1")
        .bind(id)
        .bind(new_file)
        .execute(db)
        .await?;
    files::release(db, storage, file_id).await
}

pub async fn mark_failed(db: &PgPool, id: Uuid, error: &str) -> Result<()> {
    set_status(db, id, "failed", Some(error)).await
}

/// File an item into a module. Fields left out default to the extraction.
pub async fn file(db: &PgPool, v: &Viewer, id: Uuid, req: FileRequest) -> Result<InboxItem> {
    let (household_id, user_id) = (v.household_id, v.user_id);
    let inbox_space = spaces::editable_space(db, v, "inbox_items", id).await?;
    // Whose inbox it is: the owner of its personal space.
    let sender = spaces::kind_of(db, inbox_space).await?.1;
    #[allow(clippy::type_complexity)]
    let row: (
        Uuid,
        String,
        Option<Json<Extraction>>,
        String,
        String,
        Option<Json<FileRequest>>,
    ) = sqlx::query_as(
        "SELECT i.file_id, i.status, i.extraction, f.filename, f.mime, i.edits
         FROM inbox_items i JOIN files f ON f.id = i.file_id
         WHERE i.id = $1 AND i.household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .fetch_one(db)
    .await?;
    let (file_id, status, extraction, filename, mime, edits) = row;
    if status == "filed" {
        return Err(Error::Conflict("this item is already filed".into()));
    }
    let req = req.or(edits.map(|j| j.0).unwrap_or_default());
    let x = extraction.map(|j| j.0).unwrap_or_default();
    let apps = apps::enabled(db, household_id).await?;
    let target = match req.target.as_deref() {
        Some(t) => t,
        None => place(&req, &x, &mime, apps)?,
    };
    if target == "photo" {
        return file_photo(db, v, id, sender, file_id, &mime, req.space).await;
    }
    let as_invoice = match target {
        "document" => false,
        "invoice" => true,
        other => return Err(Error::validation(format!("cannot file as {other}"))),
    };
    // Bills keep their file as a (core) document row; filing a plain document needs Documents.
    let app = if as_invoice {
        AppId::Money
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
    // Where asked, else where the sender's new items go. A bill never waits for approval.
    let space = match req.space {
        Some(s) => s,
        None => spaces::default_space(db, sender.or(user_id)).await?,
    };
    let (owner, awaiting) = if as_invoice {
        let v = match (req.space, sender) {
            (None, Some(_)) => &Viewer::member(db, household_id, sender).await?,
            _ => v,
        };
        (v.resolve(db, space).await?, None)
    } else {
        spaces::place_as(db, household_id, sender.or(user_id), space).await?
    };
    if let Some(folder) = req.folder_id
        && spaces::visible_space(db, v, "folders", folder)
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
                space: None,
            },
        ))
    } else {
        None
    };

    let doc_id = new_id();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO documents (id, household_id, file_id, folder_id, title, kind, doc_date, notes,
                                tags, content_text, created_by, space_id, reading,
                                folder_set_by_member, tags_set_by_member)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $4 IS NOT NULL, $14)",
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
    .bind(Json(&x))
    .bind(req.tags.is_some())
    .execute(&mut *tx)
    .await?;
    // The file follows the document into its space.
    sqlx::query("UPDATE files SET space_id = $2 WHERE id = $1")
        .bind(file_id)
        .bind(owner)
        .execute(&mut *tx)
        .await?;
    let (filed_as, filed_id) = match invoice {
        Some((currency, mut inv)) => {
            inv.document_id = Some(doc_id);
            let inv_id =
                invoices::insert(&mut *tx, household_id, user_id, owner, &currency, &inv).await?;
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
    if filed_as == "invoice" {
        crate::apps::money::merchants::after_change(db, household_id).await;
    }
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
    let (owner, awaiting) = spaces::place_as(db, household_id, member, space).await?;
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE files SET space_id = $2 WHERE id = $1")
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

/// Keep what the member changed, for when they accept the item.
pub async fn edit(db: &PgPool, v: &Viewer, id: Uuid, edits: FileRequest) -> Result<InboxItem> {
    spaces::editable_space(db, v, "inbox_items", id).await?;
    if let Some(t) = &edits.target
        && !["document", "invoice", "photo"].contains(&t.as_str())
    {
        return Err(Error::validation(format!("cannot file as {t}")));
    }
    if let Some(k) = &edits.kind
        && !KINDS.contains(&k.as_str())
    {
        return Err(Error::validation(format!("unknown kind {k}")));
    }
    if edits.amount_minor.is_some_and(|a| a < 0) {
        return Err(Error::validation("amount cannot be negative"));
    }
    let done = sqlx::query(
        "UPDATE inbox_items SET edits = $3
         WHERE id = $1 AND household_id = $2 AND status <> 'filed'",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(Json(&edits))
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::Conflict("this item is already filed".into()));
    }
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
pub async fn delete(db: &PgPool, storage: &Stores, v: &Viewer, id: Uuid) -> Result<()> {
    spaces::editable_space(db, v, "inbox_items", id).await?;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn bill() -> Extraction {
        Extraction {
            kind: "invoice".into(),
            money: Money {
                payee: "Swisscom".into(),
                amount: 84.5,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn an_accepted_item_goes_where_it_belongs() {
        let all = apps::AppSet::all();
        let none = FileRequest::default();
        let at = |r: &FileRequest, x: &Extraction, m: &str| place(r, x, m, all).unwrap();
        assert_eq!(at(&none, &bill(), "application/pdf"), "invoice");
        // A bill without its amount, and a receipt, which is paid.
        let mut x = bill();
        x.money.amount = 0.0;
        assert_eq!(at(&none, &x, "application/pdf"), "document");
        let given = FileRequest {
            amount_minor: Some(500),
            ..Default::default()
        };
        assert_eq!(at(&given, &x, "application/pdf"), "invoice");
        let mut receipt = bill();
        receipt.kind = "receipt".into();
        assert_eq!(at(&none, &receipt, "image/jpeg"), "document");
        let photo = Extraction {
            kind: PHOTO_KIND.into(),
            ..Default::default()
        };
        assert_eq!(at(&none, &photo, "image/jpeg"), "photo");
        assert_eq!(at(&none, &photo, "application/pdf"), "document");
        // The member says it is something else.
        let contract = FileRequest {
            kind: Some("contract".into()),
            ..Default::default()
        };
        assert_eq!(at(&contract, &bill(), "application/pdf"), "document");
        // Apps that are off.
        let no_money = all.without(&["money"]);
        assert_eq!(place(&none, &bill(), "x", no_money).unwrap(), "document");
        let neither = all.without(&["money", "documents"]);
        assert!(place(&none, &bill(), "x", neither).is_err());
    }
}
