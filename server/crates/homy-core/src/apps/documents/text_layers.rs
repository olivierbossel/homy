//! Scans already stored get their text layer: Homy's scans read before the layer existed, or
//! while the local OCR was off. A background job reads each PDF document once, rebuilds the scans
//! that have no text yet (see [`crate::scan::pdf`]) and swaps their file, without reading or
//! classifying anything else again.

use crate::ai::{self, AiDefaults, Capability, Choice};
use crate::apps::{self, AppId};
use crate::error::Result;
use crate::models::Models;
use crate::reader::{Options, Reader};
use crate::storage::Stores;
use homy_jobs::Outcome;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

pub const JOB: &str = "documents.text_layers";
/// PDFs checked per job.
const BATCH: i64 = 20;

/// Whether the household reads text with the local OCR (only it says where text is on a page).
pub async fn local_ocr(
    db: &PgPool,
    household_id: Uuid,
    d: &AiDefaults,
    m: &Models,
) -> Result<bool> {
    Ok(matches!(
        ai::choice(db, household_id, d, m, Capability::DocumentText).await?,
        Choice::Local(_)
    ))
}

/// Queue the check of the household's PDF documents, when some are unchecked and none is queued.
pub async fn backfill(db: &PgPool, household_id: Uuid) -> Result<()> {
    let (waiting, queued): (bool, bool) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM documents d JOIN files f ON f.id = d.file_id
                        WHERE d.household_id = $1 AND NOT d.text_layer_checked
                          AND f.mime = 'application/pdf' AND f.import_id IS NULL),
                EXISTS (SELECT 1 FROM jobs WHERE kind = $2 AND household_id = $1
                          AND status = 'queued')",
    )
    .bind(household_id)
    .bind(JOB)
    .fetch_one(db)
    .await?;
    if waiting && !queued {
        homy_jobs::enqueue(
            db,
            homy_jobs::NewJob::new(JOB, json!({})).household(household_id),
        )
        .await?;
    }
    Ok(())
}

/// At start: queue the check for every household that reads with the local OCR.
pub async fn backfill_all(db: &PgPool, d: &AiDefaults, m: &Models) -> Result<()> {
    let households: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM households")
        .fetch_all(db)
        .await?;
    for h in households {
        if local_ocr(db, h, d, m).await? {
            backfill(db, h).await?;
        }
    }
    Ok(())
}

/// Check the household's next unchecked PDF documents; the job goes on with the rest at its next
/// turn. Nothing is checked while Documents is off or the local OCR isn't chosen, so they wait
/// for it.
pub async fn run_batch(
    db: &PgPool,
    storage: &Stores,
    d: &AiDefaults,
    m: &Models,
    household_id: Uuid,
) -> Result<Outcome> {
    if !apps::enabled(db, household_id)
        .await?
        .contains(AppId::Documents)
        || !local_ocr(db, household_id, d, m).await?
    {
        return Ok(Outcome::Done);
    }
    let job = homy_jobs::current();
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM documents d JOIN files f ON f.id = d.file_id
         WHERE d.household_id = $1 AND NOT d.text_layer_checked
           AND f.mime = 'application/pdf' AND f.import_id IS NULL",
    )
    .bind(household_id)
    .fetch_one(db)
    .await?;
    job.left(left);
    let docs: Vec<(Uuid, Uuid, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT d.id, d.file_id, f.filename, d.created_by
         FROM documents d JOIN files f ON f.id = d.file_id
         WHERE d.household_id = $1 AND NOT d.text_layer_checked
           AND f.mime = 'application/pdf' AND f.import_id IS NULL
         ORDER BY d.created_at DESC LIMIT $2",
    )
    .bind(household_id)
    .bind(BATCH)
    .fetch_all(db)
    .await?;
    for (id, file_id, filename, created_by) in &docs {
        if job.should_stop() {
            return Ok(Outcome::Again(json!({})));
        }
        if let Err(e) = check(
            db,
            storage,
            d,
            m,
            household_id,
            *id,
            *file_id,
            filename,
            *created_by,
        )
        .await
        {
            tracing::warn!(document = %id, "text layer: {e}");
        }
        sqlx::query("UPDATE documents SET text_layer_checked = true WHERE id = $1")
            .bind(id)
            .execute(db)
            .await?;
        job.step(1);
    }
    Ok(if docs.len() as i64 == BATCH {
        Outcome::Again(json!({}))
    } else {
        Outcome::Done
    })
}

/// Give one document its text layer, when it is a scan Homy made without one.
#[allow(clippy::too_many_arguments)]
async fn check(
    db: &PgPool,
    storage: &Stores,
    d: &AiDefaults,
    m: &Models,
    household_id: Uuid,
    id: Uuid,
    file_id: Uuid,
    filename: &str,
    created_by: Option<Uuid>,
) -> Result<()> {
    let file = crate::files::content(db, storage, household_id, file_id).await?;
    if crate::scan::pdf::parse(&file.bytes).is_none() {
        return Ok(());
    }
    let reading = Reader {
        db,
        defaults: d,
        models: m,
        household_id,
        uploader: created_by,
    }
    .read(
        file,
        Options {
            classify: false,
            known_text: None,
        },
    )
    .await?;
    if let Some(pdf) = reading.searchable {
        super::searchable_scan(db, storage, id, filename, file_id, pdf).await?;
    }
    Ok(())
}
