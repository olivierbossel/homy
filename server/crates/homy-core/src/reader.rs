//! One reader for every file that comes in, whether through the Inbox, a chat or an upload to
//! Documents. In order: HEIC becomes JPEG, a Swiss QR-bill gives exact payment data, the text comes
//! from the PDF's text layer or from OCR (a local model when the household chose one), then the
//! household's AI classifies the file and pulls out what the household needs. Without AI, simple rules
//! suggest what they can (see [`crate::reading_rules`]).

use crate::ai::{self, AiDefaults, Capability, Choice};
use crate::error::{Error, Result};
use crate::files::FileContent;
use crate::models::Models;
use crate::money;
use crate::qrbill::{self, QrBill};
use bytes::Bytes;
use chrono::NaiveDate;
use homy_ai::{Attachment, ExtractRequest};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::path::{Path, PathBuf};
use std::process::Command;
use utoipa::ToSchema;
use uuid::Uuid;

/// What the reader calls a personal photograph (not paperwork): it can go to Photos.
pub const PHOTO_KIND: &str = "photo";
/// Below this many characters, a file has no text worth the name (a photo, a blank scan).
pub const MIN_TEXT: usize = 50;
/// Pages of a scanned PDF that are read with OCR.
const MAX_OCR_PAGES: usize = 30;
/// Text kept from one file.
const MAX_TEXT: usize = 200_000;
/// Text sent to the AI to classify a file.
const AI_TEXT: usize = 30_000;
/// The household's most used tags offered to the AI.
const KNOWN_TAGS: i64 = 100;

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

/// What the reader found in a file.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct Extraction {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    /// Who sent or issued it (a company, an office, a person), or empty.
    #[serde(default)]
    pub issuer: String,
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
    /// Read by simple rules, without AI: something to check, never acted on by itself.
    #[serde(default)]
    pub guessed: bool,
    /// Household members the document is about (as the AI was given their names).
    #[serde(default)]
    pub people: Vec<String>,
    /// For a document of kind `other`: the existing folder that fits it, or empty.
    #[serde(default)]
    pub folder: String,
    /// For a receipt: its expense category, from the household's list, or empty.
    #[serde(default)]
    pub category: String,
    /// For a contract or policy that is paid regularly. Older readings hold one here; newer
    /// ones use `recurrings` (see [`Extraction::payments`]).
    #[serde(default)]
    pub recurring: Recurring,
    /// For a letter that sets an appointment or a deadline (older readings; see
    /// [`Extraction::appointments`]).
    #[serde(default)]
    pub appointment: Appointment,
    /// Each regular payment the document sets: a letter can cover several policies.
    #[serde(default)]
    pub recurrings: Vec<Recurring>,
    /// Each appointment or deadline the document sets.
    #[serde(default)]
    pub appointments: Vec<Appointment>,
}

/// Something a reading should have and doesn't.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Missing {
    /// No known type fits it.
    Kind,
    Title,
    Date,
    Issuer,
    Tags,
    Amount,
    Payee,
}

/// The most a bill gets while its amount or payee is unknown.
const UNPAYABLE: u8 = 50;

impl Extraction {
    /// How sure Homy is of this reading, from 0 to 100, and what lowers it: the reader's own
    /// confidence, less something for each part it didn't find.
    pub fn score(&self) -> (u8, Vec<Missing>) {
        let mut missing = Vec::new();
        let mut look = |gone: bool, what: Missing, costs: i32| {
            if gone {
                missing.push(what);
            }
            if gone { costs } else { 0 }
        };
        let empty = |s: &str| s.trim().is_empty();
        let mut lost = look(empty(&self.title), Missing::Title, 10);
        // A personal photo has no sender, date or tags to find.
        if self.kind != PHOTO_KIND {
            lost += look(empty(&self.kind) || self.kind == "other", Missing::Kind, 15);
            lost += look(self.date().is_none(), Missing::Date, 10);
            let nobody = empty(&self.issuer) && empty(&self.money.payee);
            lost += look(nobody, Missing::Issuer, 5);
            lost += look(self.tags.is_empty(), Missing::Tags, 5);
        }
        let mut unpayable = false;
        if self.kind == "invoice" {
            unpayable |= look(self.money.amount <= 0.0, Missing::Amount, 1) > 0;
            unpayable |= look(empty(&self.money.payee), Missing::Payee, 1) > 0;
        }
        let sure = (self.confidence.clamp(0.0, 1.0) * 100.0).round() as i32;
        let mut score = (sure - lost).clamp(0, 100) as u8;
        if unpayable {
            score = score.min(UNPAYABLE);
        } else if self.qr_bill {
            // Its payment is exact, whatever else is missing.
            score = score.max(95);
        }
        (score, missing)
    }
}

/// Most regular payments or appointments read from one document.
pub const MAX_PER_KIND: usize = 5;

impl Extraction {
    /// The regular payments the document sets, from a newer reading's list or an older one's
    /// single payment.
    pub fn payments(&self) -> Vec<&Recurring> {
        if self.recurrings.is_empty() {
            vec![&self.recurring]
        } else {
            self.recurrings.iter().take(MAX_PER_KIND).collect()
        }
    }

    /// The appointments the document sets, from a newer reading's list or an older one's single
    /// appointment.
    pub fn appointments(&self) -> Vec<&Appointment> {
        if self.appointments.is_empty() {
            vec![&self.appointment]
        } else {
            self.appointments.iter().take(MAX_PER_KIND).collect()
        }
    }
}

/// A regular payment a contract sets.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct Recurring {
    /// What is paid for, e.g. "Swisscom inOne".
    #[serde(default)]
    pub name: String,
    /// Amount per interval in major units; 0 when unknown.
    #[serde(default)]
    pub amount: f64,
    #[serde(default)]
    pub currency: String,
    /// `week`, `month`, `quarter`, `year`, or empty.
    #[serde(default)]
    pub interval: String,
    /// YYYY-MM-DD or empty.
    #[serde(default)]
    pub start_date: String,
    /// Days of notice to cancel; 0 when unknown.
    #[serde(default)]
    pub notice_days: i64,
    /// YYYY-MM-DD or empty.
    #[serde(default)]
    pub end_date: String,
}

/// An appointment or deadline a letter sets.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct Appointment {
    #[serde(default)]
    pub title: String,
    /// YYYY-MM-DD or empty.
    #[serde(default)]
    pub date: String,
    /// HH:MM (24 h) or empty for the whole day.
    #[serde(default)]
    pub time: String,
    #[serde(default)]
    pub location: String,
}

impl Extraction {
    pub fn date(&self) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(self.date.trim(), "%Y-%m-%d").ok()
    }
}

/// Kinds the reader may answer: the document kinds plus `photo`.
pub fn read_kinds() -> Vec<&'static str> {
    crate::documents::KINDS
        .iter()
        .copied()
        .chain([PHOTO_KIND])
        .collect()
}

/// Who reads, for whom.
pub struct Reader<'a> {
    pub db: &'a PgPool,
    pub defaults: &'a AiDefaults,
    pub models: &'a Models,
    pub household_id: Uuid,
    /// Whose AI scan allowance the reading uses.
    pub uploader: Option<Uuid>,
}

#[derive(Debug, Default)]
pub struct Options {
    /// Ask the household's AI to classify the file (within the uploader's allowance).
    pub classify: bool,
    /// Text already read from this file (for an image, an earlier transcription).
    pub known_text: Option<String>,
}

/// What came out of reading a file.
#[derive(Debug, Default)]
pub struct Reading {
    /// The file's text, page by page (one page for a file without pages).
    pub pages: Vec<String>,
    /// Pages are real pages (a PDF), so passages can name theirs.
    pub paged: bool,
    /// The AI's classification (or the simple rules' guess), the QR-bill, or both.
    pub extraction: Option<Extraction>,
    /// Why the AI didn't read the file, to show the member.
    pub note: Option<String>,
    /// A scan Homy made, again with the text read on it laid invisibly over each page, so PDF
    /// viewers can select and search it. Only for Homy's own scans read with the local OCR.
    pub searchable: Option<Bytes>,
}

impl Reading {
    pub fn text(&self) -> String {
        self.pages
            .iter()
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

pub(crate) fn truncate(s: &str, max: usize) -> &str {
    match s.char_indices().nth(max) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

fn chars(pages: &[String]) -> usize {
    pages.iter().map(|p| p.trim().chars().count()).sum()
}

/// The PDF's text layer, page by page.
pub async fn pdf_pages(bytes: Bytes) -> Vec<String> {
    tokio::task::spawn_blocking(move || pdf_extract::extract_text_from_mem_by_pages(&bytes).ok())
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// The PDF's whole text layer.
pub async fn pdf_text(bytes: Bytes) -> String {
    pdf_pages(bytes).await.join("\n")
}

/// A folder in the temp directory, removed when dropped.
struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Render the first pages of a PDF as PNG images with poppler's `pdftoppm`. Blocking. Empty when
/// the tool is missing or the PDF can't be rendered.
fn render_pdf(bytes: &[u8], max_pages: usize) -> Vec<Vec<u8>> {
    let dir = TempDir(std::env::temp_dir().join(format!("homy-pdf-{}", crate::new_id())));
    if std::fs::create_dir_all(&dir.0).is_err() {
        return Vec::new();
    }
    let input = dir.0.join("in.pdf");
    if std::fs::write(&input, bytes).is_err() {
        return Vec::new();
    }
    let ok = Command::new("pdftoppm")
        .args(["-r", "200", "-png", "-l", &max_pages.to_string()])
        .arg(&input)
        .arg(dir.0.join("page"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        tracing::warn!("pdftoppm failed or is not installed: scanned PDFs are not read locally");
        return Vec::new();
    }
    let mut pages: Vec<PathBuf> = std::fs::read_dir(&dir.0)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "png"))
                .collect()
        })
        .unwrap_or_default();
    // page-01.png, page-02.png, … (zero-padded to the page count's width)
    pages.sort();
    pages
        .iter()
        .filter_map(|p| std::fs::read(Path::new(p)).ok())
        .collect()
}

/// A scan Homy made, rebuilt with the lines read on each page (in the rendered page's pixels,
/// with that rendering's width) as its text layer. `None` for other PDFs. Blocking.
fn searchable(pdf: &[u8], lines: Vec<Option<(homy_models::ocr::OcrPage, u32)>>) -> Option<Vec<u8>> {
    use crate::scan::pdf::{self, TextBox};
    let mut pages = pdf::parse(pdf)?;
    for (page, read) in pages.iter_mut().zip(lines) {
        let Some((ocr, width)) = read else { continue };
        let k = page.width as f32 / width.max(1) as f32;
        page.text = ocr
            .lines
            .into_iter()
            .map(|l| TextBox {
                text: l.text,
                bbox: l.bbox.map(|v| v * k),
            })
            .collect();
    }
    pages
        .iter()
        .any(|p| !p.text.is_empty())
        .then(|| pdf::build(&pages))
}

/// Read the text in one image with a local OCR model.
async fn ocr_image(models: &Models, model_id: &str, bytes: Bytes, mime: String) -> Option<String> {
    ocr_lines(models, model_id, bytes, mime)
        .await
        .map(|(page, _)| page.text())
}

/// Read the lines of text in one image, where each one is, and the image's width.
async fn ocr_lines(
    models: &Models,
    model_id: &str,
    bytes: Bytes,
    mime: String,
) -> Option<(homy_models::ocr::OcrPage, u32)> {
    let spec = models.ready(model_id)?;
    let img = tokio::task::spawn_blocking(move || {
        let exif = crate::photos::read_exif(&bytes);
        crate::photos::upright(&bytes, &mime, exif.as_ref())
    })
    .await
    .ok()?;
    let img = match img {
        Ok(img) => img,
        Err(e) => {
            tracing::warn!("OCR skipped, the image can't be decoded: {e}");
            return None;
        }
    };
    match models.runtime.ocr(spec, &img).await {
        Ok(page) => Some((page, img.width())),
        Err(e) => {
            tracing::warn!("OCR failed: {e}");
            None
        }
    }
}

/// The extraction's JSON schema: entries for other apps only when those apps are on.
fn extraction_schema(hints: &Hints) -> Value {
    let mut schema = base_schema();
    let mut add = |name: &str, value: Value| {
        schema["properties"][name] = value;
        if let Some(r) = schema["required"].as_array_mut() {
            r.push(json!(name));
        }
    };
    if hints.categories.is_some() {
        add(
            "category",
            json!({ "type": "string", "description": "Only for receipts: the expense category from the list given, else empty" }),
        );
    }
    if hints.recurring {
        add(
            "recurrings",
            json!({
                "type": "array",
                "maxItems": MAX_PER_KIND,
                "description": "Each regular payment the document sets, for contracts and policies (subscription, insurance premium, rent): one per policy or contract when it covers several; empty otherwise",
                "items": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "What is paid for, e.g. \"Swisscom inOne\"" },
                    "amount": { "type": "number", "description": "Amount per interval, major units" },
                    "currency": { "type": "string", "description": "ISO 4217" },
                    "interval": { "type": "string", "enum": ["", "week", "month", "quarter", "year"] },
                    "start_date": { "type": "string", "description": "YYYY-MM-DD or empty" },
                    "notice_days": { "type": "integer", "description": "Days of notice to cancel, 0 if unknown" },
                    "end_date": { "type": "string", "description": "YYYY-MM-DD or empty" }
                },
                "required": ["name", "amount", "currency", "interval", "start_date", "notice_days", "end_date"],
                "additionalProperties": false
                }
            }),
        );
    }
    if hints.appointment {
        add(
            "appointments",
            json!({
                "type": "array",
                "maxItems": MAX_PER_KIND,
                "description": "Each appointment or deadline the document sets for the household; empty otherwise",
                "items": {
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "Short, e.g. \"Dentist – Dr Rossi\"" },
                    "date": { "type": "string", "description": "YYYY-MM-DD or empty" },
                    "time": { "type": "string", "description": "HH:MM, 24 h, or empty for the whole day" },
                    "location": { "type": "string" }
                },
                "required": ["title", "date", "time", "location"],
                "additionalProperties": false
                }
            }),
        );
    }
    schema
}

fn base_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "kind": { "type": "string", "enum": read_kinds() },
            "title": { "type": "string", "description": "Short specific title in the document's language, e.g. \"Swisscom – December 2026\"" },
            "issuer": { "type": "string", "description": "Who sent or issued it (company, office, person), or empty" },
            "date": { "type": "string", "description": "Document date YYYY-MM-DD, or empty" },
            "tags": { "type": "array", "items": { "type": "string" }, "description": "1-5 lowercase tags" },
            "summary": { "type": "string", "description": "One sentence: what this is and what (if anything) the household must do" },
            "text": { "type": "string", "description": "Full transcription of the text; empty when the text was given to you" },
            "confidence": { "type": "number", "description": "0-1: how sure you are of the kind, title, date, tags and other key fields together" },
            "people": { "type": "array", "items": { "type": "string" }, "description": "Household members this document is about (names from the list given), or []" },
            "folder": { "type": "string", "description": "Only when kind is other: the existing folder path from the list given that clearly fits, else empty" },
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
        "required": ["kind", "title", "issuer", "date", "tags", "summary", "text", "confidence", "people", "folder", "money"],
        "additionalProperties": false
    })
}

const SYSTEM: &str = "You sort a family's incoming paperwork (Switzerland/France, often French, \
    German or English). Classify the file, transcribe it and pull out what the household needs: \
    who it is from, dates and, for bills and receipts, the amount, currency, due date, payment \
    reference and IBAN. Be honest in `confidence`: below 0.6 when the image is blurry or the kind \
    is unclear. A personal photograph (people, places, a moment) rather than paperwork is kind \
    `photo`, with a short title of what it shows.";

/// Overlay exact QR-bill data on whatever the model read.
pub fn apply_qr(x: &mut Extraction, q: &QrBill, ai_read: bool) {
    x.kind = "invoice".into();
    x.qr_bill = true;
    if !q.creditor.is_empty() {
        x.money.payee = q.creditor.clone();
        if x.issuer.trim().is_empty() {
            x.issuer = q.creditor.clone();
        }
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

/// Folders offered to the AI for documents of no known kind.
const KNOWN_FOLDERS: usize = 150;

/// What the AI is told about the household.
#[derive(Debug, Default)]
struct Hints {
    tags: Vec<String>,
    members: Vec<String>,
    folders: Vec<String>,
    /// Expense categories, when a receipt can become an expense.
    categories: Option<Vec<String>>,
    /// Ask for a contract's regular payment.
    recurring: bool,
    /// Ask for an appointment a letter sets.
    appointment: bool,
}

/// The household's most used document tags, for the AI to reuse.
async fn known_tags(db: &PgPool, household_id: Uuid) -> Result<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT t FROM documents d, unnest(d.tags) t WHERE d.household_id = $1
         GROUP BY t ORDER BY count(*) DESC, t LIMIT $2",
    )
    .bind(household_id)
    .bind(KNOWN_TAGS)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(t,)| t).collect())
}

/// What the AI is given: the text when there is enough of it, otherwise the file itself.
enum AiInput {
    Text(String),
    File(Attachment),
}

/// Turn HEIC into JPEG, which every reader understands.
async fn readable(f: FileContent) -> FileContent {
    if !crate::heif::is_heif(&f.mime) {
        return f;
    }
    let bytes = f.bytes.clone();
    match tokio::task::spawn_blocking(move || crate::heif::to_jpeg(&bytes)).await {
        Ok(Ok(jpeg)) => FileContent {
            bytes: Bytes::from(jpeg),
            mime: "image/jpeg".into(),
            ..f
        },
        Ok(Err(e)) => {
            tracing::warn!("{e}");
            f
        }
        Err(e) => {
            tracing::warn!("{e}");
            f
        }
    }
}

/// A bill to try a model with.
const SAMPLE: &str = "Services industriels de Lausanne\nPlace Chauderon 27, 1003 Lausanne\n\n\
    Famille Martin\nRue du Lac 4\n1006 Lausanne\n\nFacture 2026-04417\nDate de facture: 03.11.2026\n\
    Échéance: 03.12.2026\n\nÉlectricité 412 kWh            CHF 118.65\nEau 38 m3                      CHF 74.10\n\
    Total à payer: CHF 192.75\nCompte: CH93 0076 2011 6238 5295 7";

/// How long `provider` takes to read a bill once it is loaded, and that it reads it at all.
pub async fn time_reading(
    provider: &dyn homy_ai::AiProvider,
) -> std::result::Result<std::time::Duration, homy_ai::AiError> {
    provider
        .complete("Reply with the single word OK.", "ping")
        .await?;
    let start = std::time::Instant::now();
    provider
        .extract(&ExtractRequest {
            system: SYSTEM.into(),
            instructions: format!("Leave `text` empty. The file's text follows.\n\n{SAMPLE}"),
            schema: extraction_schema(&Hints::default()),
            attachments: vec![],
        })
        .await?;
    Ok(start.elapsed())
}

impl Reader<'_> {
    /// Read a file. `Err` only for provider failures worth a retry.
    pub async fn read(&self, f: FileContent, opts: Options) -> Result<Reading> {
        let f = readable(f).await;
        let image = f.mime.starts_with("image/") && !crate::heif::is_heif(&f.mime);
        let pdf = f.mime == "application/pdf";

        // A Swiss QR-bill gives exact payment data, with or without AI.
        let qr = if image {
            let bytes = f.bytes.clone();
            tokio::task::spawn_blocking(move || qrbill::decode_image(&bytes))
                .await
                .ok()
                .flatten()
        } else {
            None
        };

        let text_choice = ai::choice(
            self.db,
            self.household_id,
            self.defaults,
            self.models,
            Capability::DocumentText,
        )
        .await?;
        let local_ocr = match &text_choice {
            Choice::Local(id) => Some(id.clone()),
            _ => None,
        };

        let mut provider = None;
        if opts.classify {
            provider = ai::provider_if_ready(
                self.db,
                self.household_id,
                self.defaults,
                Some(self.models),
                Capability::DocumentReading,
            )
            .await?;
        }
        // A service reads scans when the household chose one, unless the same one reads the file
        // below anyway.
        let ocr_service = match &text_choice {
            Choice::Provider(p)
                if !provider
                    .as_ref()
                    .is_some_and(|r| r.name() == p.name() && r.model() == p.model()) =>
            {
                Some(p.clone())
            }
            _ => None,
        };

        // The text: the PDF's layer, text files as they are, OCR for images and scanned PDFs.
        let mut reading = Reading::default();
        if pdf {
            reading.pages = pdf_pages(f.bytes.clone()).await;
            reading.paged = true;
            if chars(&reading.pages) < MIN_TEXT
                && let Some(model) = &local_ocr
            {
                let bytes = f.bytes.clone();
                let images = tokio::task::spawn_blocking(move || render_pdf(&bytes, MAX_OCR_PAGES))
                    .await
                    .unwrap_or_default();
                let mut pages = Vec::new();
                let mut lines = Vec::new();
                for png in images {
                    let read =
                        ocr_lines(self.models, model, Bytes::from(png), "image/png".into()).await;
                    pages.push(read.as_ref().map(|(p, _)| p.text()).unwrap_or_default());
                    lines.push(read);
                }
                if chars(&pages) > chars(&reading.pages) {
                    reading.pages = pages;
                    let bytes = f.bytes.clone();
                    reading.searchable =
                        tokio::task::spawn_blocking(move || searchable(&bytes, lines))
                            .await
                            .ok()
                            .flatten()
                            .map(Bytes::from);
                }
            }
        } else if f.mime.starts_with("text/") || f.mime == "application/json" {
            reading.pages = vec![String::from_utf8_lossy(&f.bytes).into_owned()];
        } else if let Some(t) = opts.known_text.filter(|t| !t.trim().is_empty()) {
            reading.pages = vec![t];
        } else if image
            && let Some(model) = &local_ocr
            && let Some(t) = ocr_image(self.models, model, f.bytes.clone(), f.mime.clone()).await
        {
            reading.pages = vec![t];
        }
        if let Some(p) = ocr_service
            && (image || pdf)
            && chars(&reading.pages) < MIN_TEXT
        {
            match self
                .transcribe(p.as_ref(), &f, pdf, provider.is_none())
                .await
            {
                Ok(Ok(pages)) if chars(&pages) > chars(&reading.pages) => reading.pages = pages,
                Ok(Ok(_)) => {}
                Ok(Err(note)) => reading.note = Some(note),
                Err(e) if qr.is_some() => {
                    tracing::warn!("text not read, using the QR-bill only: {e}");
                }
                Err(e) => return Err(e),
            }
        }
        for p in &mut reading.pages {
            *p = truncate(p.trim(), MAX_TEXT).to_string();
        }

        // The AI classifies, from the text when there is enough, else from the file (unless the
        // household turned reading files with AI off).
        let mut x: Option<Extraction> = None;
        if opts.classify {
            if provider.is_some()
                && let Some(b) = ai::blocked(
                    self.db,
                    self.household_id,
                    self.uploader,
                    ai::UsageKind::Scan,
                )
                .await?
            {
                provider = None;
                reading.note = Some(b.message());
            }
            let text = reading.text();
            let input = if text.chars().count() >= MIN_TEXT {
                Some(AiInput::Text(text))
            } else if matches!(text_choice, Choice::Off) && !image {
                None
            } else if image || pdf {
                Some(AiInput::File(Attachment::new(
                    f.bytes.to_vec(),
                    f.mime.clone(),
                )))
            } else {
                None
            };
            match (provider, input) {
                (Some(p), Some(input)) => {
                    let hints = self.hints().await?;
                    match self.classify(p.as_ref(), &f.filename, input, &hints).await {
                        Ok(Ok((e, usage))) => {
                            ai::record(
                                self.db,
                                self.household_id,
                                self.uploader,
                                ai::UsageKind::Scan,
                                1,
                                usage,
                            )
                            .await?;
                            // The AI's transcription when nothing better was read.
                            if chars(&reading.pages) < MIN_TEXT && !e.text.trim().is_empty() {
                                reading.pages = vec![truncate(e.text.trim(), MAX_TEXT).to_string()];
                                reading.paged = false;
                            }
                            x = Some(e);
                        }
                        Ok(Err(msg)) => reading.note = Some(msg),
                        // With a QR-bill in hand, a provider outage is not worth a retry.
                        Err(e) if qr.is_some() => {
                            tracing::warn!("AI read failed, using the QR-bill only: {e}");
                        }
                        Err(e) => return Err(e),
                    }
                }
                (None, _) => {}
                (Some(_), None) => {
                    reading.note = Some("This file type can't be read automatically.".into());
                }
            }
        }
        // Without AI, what simple rules find in the text. A QR-bill says better, and exactly.
        if opts.classify && x.is_none() && qr.is_none() && chars(&reading.pages) >= MIN_TEXT {
            x = crate::reading_rules::read(&reading.text(), chrono::Utc::now().date_naive());
        }
        if let Some(q) = &qr {
            let ai_read = x.is_some();
            apply_qr(x.get_or_insert_with(Extraction::default), q, ai_read);
        }
        if let Some(e) = &mut x {
            e.text = reading.text();
        }
        reading.extraction = x;
        Ok(reading)
    }

    /// The text of a scan or a photo of paper, page by page, from the service the household chose
    /// for it. `counts`: nothing else counts this file against the member's monthly limit.
    async fn transcribe(
        &self,
        provider: &dyn homy_ai::AiProvider,
        f: &FileContent,
        pdf: bool,
        counts: bool,
    ) -> Result<std::result::Result<Vec<String>, String>> {
        if let Some(b) = ai::blocked(
            self.db,
            self.household_id,
            self.uploader,
            ai::UsageKind::Scan,
        )
        .await?
        {
            return Ok(Err(b.message()));
        }
        let mut images = Vec::new();
        if pdf {
            let bytes = f.bytes.clone();
            images = tokio::task::spawn_blocking(move || render_pdf(&bytes, MAX_OCR_PAGES))
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|png| Attachment::new(png, "image/png"))
                .collect();
        }
        if images.is_empty() {
            images.push(Attachment::new(f.bytes.to_vec(), f.mime.clone()));
        }
        let mut pages = Vec::new();
        let mut usage = homy_ai::Usage::default();
        for image in images {
            let request = ExtractRequest {
                system: "You transcribe scanned pages and photos of paper exactly.".into(),
                instructions: "Transcribe all the text into `text`, in reading order, in its own \
                               language. Add nothing. Leave it empty when there is none."
                    .into(),
                schema: json!({
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["text"],
                    "properties": { "text": { "type": "string" } },
                }),
                attachments: vec![image],
            };
            match provider.extract(&request).await {
                Ok(out) => {
                    usage += out.usage;
                    pages.push(out.value["text"].as_str().unwrap_or_default().to_string());
                }
                Err(homy_ai::AiError::Unsupported(m)) => return Ok(Err(m)),
                Err(e) => return Err(ai::ai_error(e)),
            }
        }
        ai::record(
            self.db,
            self.household_id,
            self.uploader,
            ai::UsageKind::Scan,
            counts.into(),
            usage,
        )
        .await?;
        Ok(Ok(pages))
    }

    /// Tags to reuse (when the household wants them reused), members and folders.
    async fn hints(&self) -> Result<Hints> {
        let settings = crate::documents::settings::get(self.db, self.household_id).await?;
        let tags = if settings.tags.prefer_known {
            known_tags(self.db, self.household_id).await?
        } else {
            Vec::new()
        };
        let members: Vec<String> = sqlx::query_scalar(
            "SELECT u.name FROM household_members m JOIN users u ON u.id = m.user_id
             WHERE m.household_id = $1 ORDER BY m.joined_at",
        )
        .bind(self.household_id)
        .fetch_all(self.db)
        .await?;
        let family = crate::spaces::family_of(self.db, self.household_id).await?;
        let mut folders: Vec<String> =
            crate::documents::filing::paths(self.db, self.household_id, family)
                .await?
                .into_iter()
                .map(|(_, p)| p)
                .collect();
        if let Some(u) = self.uploader
            && let Ok(mine) = crate::spaces::personal_of(self.db, self.household_id, u).await
        {
            folders.extend(
                crate::documents::filing::paths(self.db, self.household_id, mine)
                    .await?
                    .into_iter()
                    .map(|(_, p)| p),
            );
        }
        folders.truncate(KNOWN_FOLDERS);
        let wanted = crate::documents::entries::wanted(self.db, self.household_id).await?;
        let categories = if wanted.expense {
            crate::apps::accounts::ensure_categories(self.db, self.household_id).await?;
            Some(
                sqlx::query_scalar(
                    "SELECT name FROM categories WHERE household_id = $1 AND kind = 'expense'
                     ORDER BY lower(name)",
                )
                .bind(self.household_id)
                .fetch_all(self.db)
                .await?,
            )
        } else {
            None
        };
        Ok(Hints {
            tags,
            members,
            folders,
            categories,
            recurring: wanted.subscription,
            appointment: wanted.event,
        })
    }

    async fn classify(
        &self,
        provider: &dyn homy_ai::AiProvider,
        filename: &str,
        input: AiInput,
        hints: &Hints,
    ) -> Result<std::result::Result<(Extraction, homy_ai::Usage), String>> {
        let mut instructions = format!("File name: {filename}\n");
        if !hints.tags.is_empty() {
            instructions.push_str(&format!(
                "Tags the household already uses (prefer these when they fit): {}\n",
                hints.tags.join(", ")
            ));
        }
        if !hints.members.is_empty() {
            instructions.push_str(&format!(
                "Household members (for `people`): {}\n",
                hints.members.join(", ")
            ));
        }
        if !hints.folders.is_empty() {
            instructions.push_str(&format!(
                "Existing folders (for `folder`): {}\n",
                hints.folders.join(" | ")
            ));
        }
        if let Some(c) = hints.categories.as_ref().filter(|c| !c.is_empty()) {
            instructions.push_str(&format!(
                "Expense categories (for `category`): {}\n",
                c.join(", ")
            ));
        }
        let mut attachments = Vec::new();
        match input {
            AiInput::Text(text) => instructions.push_str(&format!(
                "Leave `text` empty. The file's text follows.\n\n{}",
                truncate(&text, AI_TEXT)
            )),
            AiInput::File(a) => {
                instructions.push_str("Transcribe all the text into `text`, then describe it.");
                attachments.push(a);
            }
        }
        let request = ExtractRequest {
            system: SYSTEM.into(),
            instructions,
            schema: extraction_schema(hints),
            attachments,
        };
        match provider.extract(&request).await {
            Ok(out) => {
                let mut x: Extraction = serde_json::from_value(out.value)
                    .map_err(|e| Error::internal(format!("unexpected AI output: {e}")))?;
                if !read_kinds().contains(&x.kind.as_str()) {
                    x.kind = "other".into();
                }
                x.tags = crate::documents::normalize_tags(
                    std::mem::take(&mut x.tags).into_iter().take(5),
                );
                x.confidence = x.confidence.clamp(0.0, 1.0);
                x.money.currency = x.money.currency.trim().to_uppercase();
                x.issuer = truncate(x.issuer.trim(), 200).to_string();
                x.people.truncate(5);
                x.folder = truncate(x.folder.trim(), 500).to_string();
                x.category = truncate(x.category.trim(), 80).to_string();
                x.recurring.currency = x.recurring.currency.trim().to_uppercase();
                x.recurrings.truncate(MAX_PER_KIND);
                for r in &mut x.recurrings {
                    r.currency = r.currency.trim().to_uppercase();
                }
                x.appointments.truncate(MAX_PER_KIND);
                Ok(Ok((x, out.usage)))
            }
            Err(homy_ai::AiError::Unsupported(m)) => Ok(Err(m)),
            Err(e) => Err(ai::ai_error(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_bill_overlays_the_reading() {
        let q = QrBill {
            creditor: "Électricité Romande SA".into(),
            creditor_address: String::new(),
            reference_type: "QRR".into(),
            amount_minor: Some(8450),
            currency: "CHF".into(),
            iban: "CH4431999123000889012".into(),
            reference: "210000000003139471430009017".into(),
            message: String::new(),
        };
        let mut x = Extraction::default();
        apply_qr(&mut x, &q, false);
        assert_eq!(x.kind, "invoice");
        assert_eq!(x.issuer, "Électricité Romande SA");
        assert!((x.money.amount - 84.5).abs() < 1e-9);
        assert_eq!(x.confidence, 1.0);
    }

    #[test]
    fn the_score_falls_with_what_is_missing() {
        let full = Extraction {
            kind: "contract".into(),
            title: "Lease".into(),
            issuer: "Régie du Lac".into(),
            date: "2026-12-01".into(),
            tags: vec!["home".into()],
            confidence: 0.92,
            ..Default::default()
        };
        assert_eq!(full.score(), (92, vec![]));
        let bare = Extraction {
            date: String::new(),
            tags: vec![],
            ..full.clone()
        };
        assert_eq!(bare.score(), (77, vec![Missing::Date, Missing::Tags]));
        // A bill nobody could pay is never sure.
        let bill = Extraction {
            kind: "invoice".into(),
            ..full.clone()
        };
        assert_eq!(bill.score(), (50, vec![Missing::Amount, Missing::Payee]));
        // A QR-bill's payment is exact.
        let mut qr = Extraction {
            qr_bill: true,
            tags: vec![],
            ..bill
        };
        qr.money.amount = 84.5;
        qr.money.payee = "Swisscom".into();
        assert_eq!(qr.score(), (95, vec![Missing::Tags]));
        let photo = Extraction {
            kind: PHOTO_KIND.into(),
            title: "Beach".into(),
            confidence: 0.95,
            ..Default::default()
        };
        assert_eq!(photo.score(), (95, vec![]));
        assert_eq!(Extraction::default().score().0, 0);
    }

    #[test]
    fn reading_joins_non_empty_pages() {
        let r = Reading {
            pages: vec!["Page one".into(), "  ".into(), "Page three".into()],
            ..Default::default()
        };
        assert_eq!(r.text(), "Page one\n\nPage three");
    }
}
