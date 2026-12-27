//! Search by meaning: the vectors of documents' passages, made by the model the household searches
//! with. Vectors of different models can't be compared, so when that model changes (another
//! choice, a download that finished) a background job makes them again, a few passages at a time.
//! Until then those documents are found by their words.

use crate::ai::{self, AiDefaults, TextEmbedder};
use crate::error::Result;
use crate::models::Models;
use homy_jobs::Outcome;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

pub const JOB: &str = "documents.embed";
/// Passages embedded in one request.
const BATCH: usize = 32;
/// Passages embedded per job.
const PER_JOB: i64 = 256;
/// A document is left out of the results when it is this much further from a search than the
/// closest one, with a model that has a least similarity.
pub(super) const MARGIN: f64 = 0.08;

/// The vector of each text, or `None` when the model failed: the passages are kept without, for
/// the background job to try again.
pub(super) async fn passages(
    embedder: &TextEmbedder<'_>,
    texts: &[String],
) -> std::result::Result<Vec<pgvector::Vector>, String> {
    let mut out = Vec::with_capacity(texts.len());
    for batch in texts.chunks(BATCH) {
        let v = embedder.passages(batch).await?;
        if v.len() != batch.len() {
            return Err("the embedder skipped passages".into());
        }
        out.extend(v.into_iter().map(pgvector::Vector::from));
    }
    Ok(out)
}

/// What the job works on: passages without a vector of the model in use ($2).
const WAITING: &str = "FROM document_chunks c JOIN documents d ON d.id = c.document_id
     WHERE c.household_id = $1 AND c.embed_model IS DISTINCT FROM $2";

/// Queue the household's passages that the model in use hasn't embedded, when there are some and
/// the job isn't queued. Nothing to do when it searches by words only.
pub async fn backfill(db: &PgPool, household_id: Uuid, d: &AiDefaults, m: &Models) -> Result<()> {
    let Some(embedder) = ai::embedder(db, household_id, d, m).await? else {
        return Ok(());
    };
    let (waiting, queued): (bool, bool) = sqlx::query_as(&format!(
        "SELECT EXISTS (SELECT 1 {WAITING}),
                EXISTS (SELECT 1 FROM jobs WHERE kind = $3 AND household_id = $1
                          AND status = 'queued')"
    ))
    .bind(household_id)
    .bind(embedder.model())
    .bind(JOB)
    .fetch_one(db)
    .await?;
    if waiting && !queued {
        enqueue(db, household_id).await?;
    }
    Ok(())
}

async fn enqueue(db: &PgPool, household_id: Uuid) -> Result<()> {
    homy_jobs::enqueue(
        db,
        homy_jobs::NewJob::new(JOB, json!({})).household(household_id),
    )
    .await?;
    Ok(())
}

/// [`backfill`] for every household: at start, and when a model arrives.
pub async fn backfill_all(db: &PgPool, d: &AiDefaults, m: &Models) -> Result<()> {
    let households: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM households")
        .fetch_all(db)
        .await?;
    for h in households {
        backfill(db, h, d, m).await?;
    }
    Ok(())
}

/// Embed the household's next passages, the newest documents first; the job goes on with the rest
/// at its next turn. An error is the model's: the job is tried again later.
pub async fn run_batch(
    db: &PgPool,
    d: &AiDefaults,
    m: &Models,
    household_id: Uuid,
) -> Result<Outcome> {
    let Some(embedder) = ai::embedder(db, household_id, d, m).await? else {
        return Ok(Outcome::Done);
    };
    let job = homy_jobs::current();
    let left: i64 = sqlx::query_scalar(&format!("SELECT count(*) {WAITING}"))
        .bind(household_id)
        .bind(embedder.model())
        .fetch_one(db)
        .await?;
    job.left(left);
    let waiting: Vec<(Uuid, String, String)> = sqlx::query_as(&format!(
        "SELECT c.id, d.title, c.text {WAITING}
         ORDER BY d.created_at DESC, d.id, c.ord LIMIT $3"
    ))
    .bind(household_id)
    .bind(embedder.model())
    .bind(PER_JOB)
    .fetch_all(db)
    .await?;
    for batch in waiting.chunks(BATCH) {
        if job.should_stop() {
            return Ok(Outcome::Again(json!({})));
        }
        let texts: Vec<String> = batch.iter().map(|(_, t, p)| input(t, p)).collect();
        let vectors = passages(&embedder, &texts)
            .await
            .map_err(crate::error::Error::Unavailable)?;
        let ids: Vec<Uuid> = batch.iter().map(|(id, _, _)| *id).collect();
        sqlx::query(
            "UPDATE document_chunks c SET embedding = v.embedding, embed_model = $3
             FROM unnest($1::uuid[], $2::vector[]) AS v(id, embedding) WHERE c.id = v.id",
        )
        .bind(&ids)
        .bind(&vectors)
        .bind(embedder.model())
        .execute(db)
        .await?;
        job.step(batch.len() as i64);
    }
    Ok(if waiting.len() as i64 == PER_JOB {
        Outcome::Again(json!({}))
    } else {
        Outcome::Done
    })
}

/// What is embedded for a passage: its document's title says what it is part of.
pub(super) fn input(title: &str, passage: &str) -> String {
    format!("{title}\n{passage}")
}
