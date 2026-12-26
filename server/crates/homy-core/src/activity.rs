//! What a household's background jobs are doing: for the owner and admins in Settings → Activity.

use crate::ai::AiDefaults;
use crate::apps::{
    self, AppId,
    photos::{analysis, compression},
};
use crate::models::Models;
use crate::spaces::Viewer;
use crate::{Error, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::time::Duration;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Every job kind, with the app it belongs to (`None`: the core). A turned-off app's kinds are
/// hidden.
pub const KINDS: &[(&str, Option<AppId>)] = &[
    ("photo.thumbnail", Some(AppId::Photos)),
    (analysis::ANALYZE_JOB, Some(AppId::Photos)),
    (analysis::BACKFILL_JOB, Some(AppId::Photos)),
    (analysis::FACES_BACK_JOB, Some(AppId::Photos)),
    (compression::COMPRESS_JOB, Some(AppId::Photos)),
    (compression::LIBRARY_JOB, Some(AppId::Photos)),
    ("inbox.process", None),
    ("document.index", Some(AppId::Documents)),
    (crate::documents::translations::JOB, Some(AppId::Documents)),
    (crate::documents::text_layers::JOB, Some(AppId::Documents)),
    ("transactions.categorize", Some(AppId::Money)),
    ("storage.place", None),
    ("storage.import_scan", None),
    ("storage.delete", None),
    (crate::mailboxes::POLL_JOB, None),
];

/// How long finished jobs stay in the history.
pub const HISTORY: Duration = Duration::from_secs(7 * 24 * 3600);
/// How long dismissed failures are kept before they are deleted.
pub const DISMISSED: Duration = Duration::from_secs(30 * 24 * 3600);

fn app_of(kind: &str) -> Option<AppId> {
    KINDS.iter().find(|(k, _)| *k == kind).and_then(|(_, a)| *a)
}

/// The kinds of jobs a household shows: every kind but those of apps that are off.
async fn hidden_kinds(db: &PgPool, household_id: Uuid) -> Result<Vec<String>> {
    let on = apps::enabled(db, household_id).await?;
    Ok(KINDS
        .iter()
        .filter(|(_, app)| app.is_some_and(|a| !on.contains(a)))
        .map(|(k, _)| k.to_string())
        .collect())
}

/// How far a long piece of work has come.
#[derive(Debug, Serialize, ToSchema)]
pub struct Progress {
    pub done: i64,
    pub total: i64,
}

/// One kind of job in the summary.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct KindSummary {
    pub kind: String,
    /// The app it belongs to; none for the core.
    #[sqlx(skip)]
    pub app: Option<AppId>,
    pub queued: i64,
    pub running: i64,
    /// Failures not dismissed.
    pub failed: i64,
    /// Finished in the last 24 hours.
    pub done_today: i64,
    /// For photo analysis: photos analysed of the library.
    #[sqlx(skip)]
    pub progress: Option<Progress>,
}

/// The household's background work.
#[derive(Debug, Serialize, ToSchema)]
pub struct Activity {
    /// When the owner paused the household's jobs; none while they run.
    pub paused_at: Option<DateTime<Utc>>,
    /// Kinds with something to show, in the registry's order.
    pub kinds: Vec<KindSummary>,
}

pub async fn summary(
    db: &PgPool,
    d: &AiDefaults,
    m: &Models,
    household_id: Uuid,
) -> Result<Activity> {
    let paused_at: Option<DateTime<Utc>> =
        sqlx::query_scalar("SELECT jobs_paused_at FROM households WHERE id = $1")
            .bind(household_id)
            .fetch_one(db)
            .await?;
    let hidden = hidden_kinds(db, household_id).await?;
    let mut kinds: Vec<KindSummary> = sqlx::query_as(
        "SELECT kind,
                count(*) FILTER (WHERE status = 'queued') AS queued,
                count(*) FILTER (WHERE status = 'running') AS running,
                count(*) FILTER (WHERE status = 'failed' AND dismissed_at IS NULL) AS failed,
                count(*) FILTER (WHERE status = 'done' AND updated_at > now() - interval '1 day')
                    AS done_today
         FROM jobs WHERE household_id = $1 AND kind <> ALL($2)
         GROUP BY kind",
    )
    .bind(household_id)
    .bind(&hidden)
    .fetch_all(db)
    .await?;
    kinds.retain(|k| k.queued + k.running + k.failed + k.done_today > 0);
    for k in &mut kinds {
        k.app = app_of(&k.kind);
    }
    if !hidden.iter().any(|k| k == analysis::ANALYZE_JOB) {
        let s = analysis::status(db, d, m, &Viewer::system(household_id)).await?;
        if !s.on.is_empty() && s.total > 0 {
            let progress = Progress {
                done: s.analysed,
                total: s.total,
            };
            match kinds.iter_mut().find(|k| k.kind == analysis::ANALYZE_JOB) {
                Some(k) => k.progress = Some(progress),
                None => kinds.push(KindSummary {
                    kind: analysis::ANALYZE_JOB.into(),
                    app: Some(AppId::Photos),
                    queued: 0,
                    running: 0,
                    failed: 0,
                    done_today: 0,
                    progress: Some(progress),
                }),
            }
        }
    }
    let order = |kind: &str| {
        KINDS
            .iter()
            .position(|(k, _)| *k == kind)
            .unwrap_or(usize::MAX)
    };
    kinds.sort_by(|a, b| {
        order(&a.kind)
            .cmp(&order(&b.kind))
            .then(a.kind.cmp(&b.kind))
    });
    Ok(Activity { paused_at, kinds })
}

/// Which jobs to list.
#[derive(Debug, Clone, Copy, Default, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum JobList {
    /// Running, then waiting.
    #[default]
    Now,
    /// Failures not dismissed.
    Failed,
    /// Finished or failed in the last 7 days, newest first.
    History,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct JobQuery {
    #[serde(default)]
    #[param(inline)]
    pub list: JobList,
    /// Only this kind.
    pub kind: Option<String>,
    /// History: only jobs that changed before this (the last one of the previous page).
    pub before: Option<DateTime<Utc>>,
    /// At most this many (default 50, at most 200).
    pub limit: Option<i64>,
}

/// A background job.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct JobItem {
    pub id: Uuid,
    pub kind: String,
    /// `queued`, `running`, `done` or `failed`.
    pub status: String,
    pub attempts: i32,
    pub max_attempts: i32,
    pub last_error: Option<String>,
    /// What it works on (a file name, a document's title…), when the viewer may see it.
    pub label: Option<String>,
    pub run_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// SQL that names what a job works on, for the viewer `$2`. Private items of others stay unnamed.
const LABEL: &str = "
    CASE WHEN coalesce(j.payload->>'photo_id', j.payload->>'item_id', j.payload->>'document_id',
                       j.payload->>'file_id', j.payload->>'import_id', '')
              !~ '^[0-9a-fA-F-]{36}$' THEN NULL
    WHEN j.kind IN ('photo.thumbnail', 'photo.analyze', 'photo.compress') THEN (
        SELECT f.filename FROM photos p JOIN files f ON f.id = p.file_id
        WHERE p.id = (j.payload->>'photo_id')::uuid AND space_visible_to(p.space_id, $2))
    WHEN j.kind = 'inbox.process' THEN (
        SELECT f.filename FROM inbox_items i JOIN files f ON f.id = i.file_id
        WHERE i.id = (j.payload->>'item_id')::uuid AND space_visible_to(i.space_id, $2))
    WHEN j.kind = 'document.index' THEN (
        SELECT d.title FROM documents d
        WHERE d.id = (j.payload->>'document_id')::uuid AND space_visible_to(d.space_id, $2))
    WHEN j.kind = 'storage.place' THEN (
        SELECT f.filename FROM files f
        WHERE f.id = (j.payload->>'file_id')::uuid AND space_visible_to(f.space_id, $2))
    WHEN j.kind = 'storage.import_scan' THEN (
        SELECT s.path FROM storage_imports s WHERE s.id = (j.payload->>'import_id')::uuid)
    END";

pub async fn list(
    db: &PgPool,
    household_id: Uuid,
    viewer: Uuid,
    q: &JobQuery,
) -> Result<Vec<JobItem>> {
    let hidden = hidden_kinds(db, household_id).await?;
    let (filter, order) = match q.list {
        JobList::Now => (
            "j.status IN ('queued', 'running')",
            "(j.status = 'running') DESC, j.run_at, j.id",
        ),
        JobList::Failed => (
            "j.status = 'failed' AND j.dismissed_at IS NULL",
            "j.updated_at DESC, j.id",
        ),
        JobList::History => (
            "j.status IN ('done', 'failed') AND j.updated_at > now() - make_interval(secs => $6)
             AND ($5::timestamptz IS NULL OR j.updated_at < $5)",
            "j.updated_at DESC, j.id",
        ),
    };
    let sql = format!(
        "SELECT j.id, j.kind, j.status, j.attempts, j.max_attempts, j.last_error,
                {LABEL} AS label, j.run_at, j.created_at, j.updated_at
         FROM jobs j
         WHERE j.household_id = $1 AND j.kind <> ALL($3)
           AND ($4::text IS NULL OR j.kind = $4) AND {filter}
         ORDER BY {order}
         LIMIT $7"
    );
    Ok(sqlx::query_as(&sql)
        .bind(household_id)
        .bind(viewer)
        .bind(&hidden)
        .bind(&q.kind)
        .bind(q.before)
        .bind(HISTORY.as_secs_f64())
        .bind(q.limit.unwrap_or(50).clamp(1, 200))
        .fetch_all(db)
        .await?)
}

/// Undismissed failures, for the badge.
pub async fn failed_count(db: &PgPool, household_id: Uuid) -> Result<i64> {
    let hidden = hidden_kinds(db, household_id).await?;
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM jobs
         WHERE household_id = $1 AND status = 'failed' AND dismissed_at IS NULL
           AND kind <> ALL($2)",
    )
    .bind(household_id)
    .bind(&hidden)
    .fetch_one(db)
    .await?)
}

/// Run a failed job again. What it works on, marked failed after its last attempt, waits again too
/// (an Inbox item is read again, a photo processed again), so the retry isn't skipped.
pub async fn retry(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<()> {
    let job: Option<(String, serde_json::Value)> = sqlx::query_as(
        "SELECT kind, payload FROM jobs WHERE id = $1 AND household_id = $2 AND status = 'failed'",
    )
    .bind(id)
    .bind(household_id)
    .fetch_optional(db)
    .await?;
    let Some((kind, payload)) = job else {
        return Err(Error::NotFound("no failed job with this id".into()));
    };
    let reset = match kind.as_str() {
        "inbox.process" => Some((
            "UPDATE inbox_items SET status = 'processing', error = NULL
             WHERE id = $1 AND household_id = $2 AND status = 'failed'",
            "item_id",
        )),
        "photo.thumbnail" => Some((
            "UPDATE photos SET status = 'pending'
             WHERE id = $1 AND household_id = $2 AND status = 'failed'",
            "photo_id",
        )),
        "document.index" => Some((
            "UPDATE documents SET status = 'pending'
             WHERE id = $1 AND household_id = $2 AND status = 'failed'",
            "document_id",
        )),
        _ => None,
    };
    if let Some((sql, field)) = reset
        && let Some(item) = payload[field].as_str().and_then(|s| s.parse::<Uuid>().ok())
    {
        sqlx::query(sql)
            .bind(item)
            .bind(household_id)
            .execute(db)
            .await?;
    }
    if homy_jobs::retry(db, household_id, id).await? {
        Ok(())
    } else {
        Err(Error::NotFound("no failed job with this id".into()))
    }
}

/// Dismiss one failure, or all of them. Returns how many were dismissed.
pub async fn dismiss(db: &PgPool, household_id: Uuid, id: Option<Uuid>) -> Result<u64> {
    let r = sqlx::query(
        "UPDATE jobs SET dismissed_at = now()
         WHERE household_id = $1 AND status = 'failed' AND dismissed_at IS NULL
           AND ($2::uuid IS NULL OR id = $2)",
    )
    .bind(household_id)
    .bind(id)
    .execute(db)
    .await?;
    if id.is_some() && r.rows_affected() == 0 {
        return Err(Error::NotFound("no failure with this id".into()));
    }
    Ok(r.rows_affected())
}

/// Pause or resume the household's jobs. A job already running finishes.
pub async fn pause(db: &PgPool, household_id: Uuid, paused: bool) -> Result<()> {
    sqlx::query(
        "UPDATE households SET jobs_paused_at = CASE WHEN $2 THEN coalesce(jobs_paused_at, now()) END
         WHERE id = $1",
    )
    .bind(household_id)
    .bind(paused)
    .execute(db)
    .await?;
    if !paused {
        sqlx::query("SELECT pg_notify($1, '')")
            .bind(homy_jobs::CHANNEL)
            .execute(db)
            .await?;
    }
    Ok(())
}

/// Forget old finished jobs and dismissed failures.
pub async fn cleanup(db: &PgPool) -> Result<u64> {
    Ok(homy_jobs::cleanup(db, HISTORY, DISMISSED).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_worker_kind_is_known() {
        for kind in [
            crate::documents::INDEX_JOB,
            crate::accounts::CATEGORIZE_JOB,
            crate::inbox::PROCESS_JOB,
            crate::photos::THUMB_JOB,
            analysis::ANALYZE_JOB,
            analysis::BACKFILL_JOB,
            analysis::FACES_BACK_JOB,
            crate::storage::place::PLACE_JOB,
            crate::storage::place::DELETE_JOB,
            crate::storage::import::SCAN_JOB,
            crate::mailboxes::POLL_JOB,
        ] {
            assert!(
                KINDS.iter().any(|(k, _)| *k == kind),
                "{kind} is not in KINDS"
            );
        }
    }
}
