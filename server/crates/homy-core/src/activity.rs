//! The household's background jobs: what runs and how far it has come, for every member but guests;
//! pausing, stopping and turning kinds of work off, for the owner and admins.

use crate::ai::AiDefaults;
use crate::apps::{
    self, AppId,
    photos::{self, analysis, compression},
};
use crate::models::{ModelDownload, Models};
use crate::storage::{Stores, import, place};
use crate::{Error, Result};
use crate::{accounts, calendar, contacts, documents, inbox, mailboxes, portable};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use std::time::Duration;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Jobs the server runs at once.
pub const WORKERS: usize = 4;

/// When a manager may stop a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// At any time.
    Any,
    /// Until it runs: stopped halfway, it would leave things half done.
    Waiting,
    /// Never: files would be left where nobody finds them.
    Never,
}

/// A kind of job.
#[derive(Debug)]
pub struct Kind {
    pub kind: &'static str,
    pub stop: Stop,
    /// Works through many items, a turn at a time: it can be paused while it runs.
    pub batch: bool,
}

const fn single(kind: &'static str, stop: Stop) -> Kind {
    Kind {
        kind,
        stop,
        batch: false,
    }
}

const fn batch(kind: &'static str) -> Kind {
    Kind {
        kind,
        stop: Stop::Any,
        batch: true,
    }
}

/// Kinds of jobs that do one thing for members, paused or turned off together.
#[derive(Debug)]
pub struct Group {
    pub id: &'static str,
    /// The app it belongs to (`None`: the core). A turned-off app's jobs are hidden.
    pub app: Option<AppId>,
    /// Homy works without it; the rest can only be paused.
    pub can_disable: bool,
    pub kinds: &'static [Kind],
}

/// Every job kind the worker runs.
pub const GROUPS: &[Group] = &[
    Group {
        id: "scans",
        app: None,
        can_disable: false,
        kinds: &[single(inbox::PROCESS_JOB, Stop::Any)],
    },
    Group {
        id: "mail",
        app: None,
        can_disable: true,
        kinds: &[single(mailboxes::POLL_JOB, Stop::Any)],
    },
    Group {
        id: "photo_thumbnails",
        app: Some(AppId::Photos),
        can_disable: false,
        kinds: &[single(photos::THUMB_JOB, Stop::Any)],
    },
    Group {
        id: "photo_analysis",
        app: Some(AppId::Photos),
        can_disable: true,
        kinds: &[
            single(analysis::ANALYZE_JOB, Stop::Any),
            batch(analysis::BACKFILL_JOB),
            batch(analysis::FACES_BACK_JOB),
        ],
    },
    Group {
        id: "photo_compression",
        app: Some(AppId::Photos),
        can_disable: true,
        kinds: &[
            single(compression::COMPRESS_JOB, Stop::Any),
            batch(compression::LIBRARY_JOB),
        ],
    },
    Group {
        id: "document_index",
        app: Some(AppId::Documents),
        can_disable: false,
        kinds: &[single(documents::INDEX_JOB, Stop::Any)],
    },
    Group {
        id: "document_meaning",
        app: Some(AppId::Documents),
        can_disable: true,
        kinds: &[batch(documents::meaning::JOB)],
    },
    Group {
        id: "document_text_layers",
        app: Some(AppId::Documents),
        can_disable: true,
        kinds: &[batch(documents::text_layers::JOB)],
    },
    Group {
        id: "document_translation",
        app: Some(AppId::Documents),
        can_disable: false,
        kinds: &[batch(documents::translations::JOB)],
    },
    Group {
        id: "transactions",
        app: Some(AppId::Money),
        can_disable: true,
        kinds: &[single(accounts::CATEGORIZE_JOB, Stop::Any)],
    },
    Group {
        id: "merchants",
        app: Some(AppId::Money),
        can_disable: false,
        kinds: &[single(apps::money::merchants::LINK_JOB, Stop::Any)],
    },
    Group {
        id: "invitations",
        app: Some(AppId::Calendar),
        can_disable: false,
        kinds: &[
            single(calendar::scheduling::INVITE_JOB, Stop::Waiting),
            single(calendar::scheduling::CANCEL_JOB, Stop::Waiting),
        ],
    },
    Group {
        id: "calendar_sync",
        app: Some(AppId::Calendar),
        can_disable: true,
        kinds: &[single(calendar::providers::SYNC_JOB, Stop::Waiting)],
    },
    Group {
        id: "contacts_sync",
        app: Some(AppId::Contacts),
        can_disable: true,
        kinds: &[single(contacts::remote::SYNC_JOB, Stop::Waiting)],
    },
    Group {
        id: "storage",
        app: None,
        can_disable: false,
        kinds: &[
            single(place::PLACE_JOB, Stop::Never),
            single(place::DELETE_JOB, Stop::Never),
        ],
    },
    Group {
        id: "storage_imports",
        app: None,
        can_disable: true,
        kinds: &[single(import::SCAN_JOB, Stop::Any)],
    },
    Group {
        id: "data",
        app: None,
        can_disable: false,
        kinds: &[
            single(portable::EXPORT_JOB, Stop::Any),
            single(portable::IMPORT_JOB, Stop::Waiting),
        ],
    },
];

/// Checks that run every few minutes. Those that went well are counted, not listed in the history,
/// where they would hide everything else.
const ROUTINE: &[&str] = &[
    mailboxes::POLL_JOB,
    calendar::providers::SYNC_JOB,
    contacts::remote::SYNC_JOB,
];

/// How long finished jobs stay in the history.
pub const HISTORY: Duration = Duration::from_secs(7 * 24 * 3600);
/// How long dismissed failures are kept before they are deleted.
pub const DISMISSED: Duration = Duration::from_secs(30 * 24 * 3600);

fn find(kind: &str) -> Option<(&'static Group, &'static Kind)> {
    GROUPS
        .iter()
        .find_map(|g| g.kinds.iter().find(|k| k.kind == kind).map(|k| (g, k)))
}

/// The app a kind of job belongs to (`None`: the core).
pub fn app_of(kind: &str) -> Option<&'static str> {
    find(kind)?.0.app.map(AppId::as_str)
}

/// The kinds of jobs a household doesn't see: those of apps that are off.
async fn hidden_kinds(db: &PgPool, household_id: Uuid) -> Result<Vec<String>> {
    let on = apps::enabled(db, household_id).await?;
    Ok(GROUPS
        .iter()
        .filter(|g| g.app.is_some_and(|a| !on.contains(a)))
        .flat_map(|g| g.kinds.iter().map(|k| k.kind.to_string()))
        .collect())
}

// ---------------------------------------------------------------- estimates

/// Finished jobs of a kind that its usual duration is taken from, at most.
const SAMPLE: i64 = 50;
/// Items, or finished jobs, it takes to say how long the rest needs.
const ENOUGH: i64 = 3;

/// Seconds left for a job that works through many items, at its own pace so far.
fn left_at_own_pace(done: i64, total: Option<i64>, active_ms: i64) -> Option<i64> {
    let left = total? - done;
    if left < 0 || done < ENOUGH || active_ms < 5_000 {
        return None;
    }
    Some((active_ms as f64 / done as f64 * left as f64 / 1000.0).ceil() as i64)
}

/// The usual duration, in ms, of each kind that finished often enough lately.
async fn usual(db: &PgPool, household_id: Uuid) -> Result<HashMap<String, f64>> {
    let rows: Vec<(String, f64)> = sqlx::query_as(
        "SELECT kind, percentile_cont(0.5) WITHIN GROUP (ORDER BY active_ms)
         FROM (SELECT kind, active_ms,
                      row_number() OVER (PARTITION BY kind ORDER BY updated_at DESC) AS n
               FROM jobs
               WHERE household_id = $1 AND status = 'done' AND finished_at IS NOT NULL) r
         WHERE n <= $2 GROUP BY kind HAVING count(*) >= $3",
    )
    .bind(household_id)
    .bind(SAMPLE)
    .bind(ENOUGH)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Seconds left for one job: a running one from its pace or its kind's usual duration.
fn left(j: &JobItem, usual: &HashMap<String, f64>) -> Option<i64> {
    if j.progress_total.is_some() || find(&j.kind).is_some_and(|(_, k)| k.batch) {
        return left_at_own_pace(j.progress_done, j.progress_total, j.active_ms);
    }
    let left = usual.get(&j.kind)? - j.active_ms as f64;
    (j.status == "running" && left > 0.0).then_some((left / 1000.0).ceil() as i64)
}

// ---------------------------------------------------------------- summary

/// What a kind of work is doing.
#[derive(Debug, Serialize, ToSchema)]
pub struct JobGroup {
    pub id: String,
    /// The app it belongs to; none for the core.
    pub app: Option<AppId>,
    /// Whether it can be turned off, or only paused.
    pub can_disable: bool,
    pub paused_at: Option<DateTime<Utc>>,
    pub disabled_at: Option<DateTime<Utc>>,
    pub queued: i64,
    pub running: i64,
    /// Failures not dismissed; 0 for members who don't manage the household.
    pub failed: i64,
    /// Finished in the last 24 hours.
    pub done_today: i64,
    /// Seconds until the waiting jobs are done, about; none when unknown or paused.
    pub eta_seconds: Option<i64>,
}

/// The household's background work.
#[derive(Debug, Serialize, ToSchema)]
pub struct Activity {
    /// When a manager paused all of the household's jobs; none while they run.
    pub paused_at: Option<DateTime<Utc>>,
    /// Every kind of work of the household's apps.
    pub groups: Vec<JobGroup>,
    /// Models this server is downloading, for every household.
    pub downloads: Vec<ModelDownload>,
}

#[derive(FromRow)]
struct KindCounts {
    kind: String,
    queued: i64,
    /// Waiting jobs that haven't started.
    fresh: i64,
    running: i64,
    failed: i64,
    done_today: i64,
}

async fn paused_at(db: &PgPool, household_id: Uuid) -> Result<Option<DateTime<Utc>>> {
    Ok(
        sqlx::query_scalar("SELECT jobs_paused_at FROM households WHERE id = $1")
            .bind(household_id)
            .fetch_one(db)
            .await?,
    )
}

/// `manager`: the owner or an admin, who sees failures.
pub async fn summary(
    db: &PgPool,
    m: &Models,
    household_id: Uuid,
    manager: bool,
) -> Result<Activity> {
    let paused = paused_at(db, household_id).await?;
    let hidden = hidden_kinds(db, household_id).await?;
    let counts: Vec<KindCounts> = sqlx::query_as(
        "SELECT kind,
                count(*) FILTER (WHERE status = 'queued') AS queued,
                count(*) FILTER (WHERE status = 'queued' AND started_at IS NULL) AS fresh,
                count(*) FILTER (WHERE status = 'running') AS running,
                count(*) FILTER (WHERE status = 'failed' AND dismissed_at IS NULL) AS failed,
                count(*) FILTER (WHERE status = 'done' AND updated_at > now() - interval '1 day')
                    AS done_today
         FROM jobs WHERE household_id = $1 GROUP BY kind",
    )
    .bind(household_id)
    .fetch_all(db)
    .await?;
    type Setting = (String, Option<DateTime<Utc>>, Option<DateTime<Utc>>);
    let settings: Vec<Setting> = sqlx::query_as(
        "SELECT kind, paused_at, disabled_at FROM job_kind_settings WHERE household_id = $1",
    )
    .bind(household_id)
    .fetch_all(db)
    .await?;
    let usual = usual(db, household_id).await?;
    let groups = GROUPS
        .iter()
        .filter(|g| !hidden.iter().any(|h| h == g.kinds[0].kind))
        .map(|g| {
            let of = |kind: &str| g.kinds.iter().any(|k| k.kind == kind);
            let set = settings.iter().find(|s| of(&s.0));
            let mine: Vec<&KindCounts> = counts.iter().filter(|c| of(&c.kind)).collect();
            let sum = |f: fn(&KindCounts) -> i64| mine.iter().map(|c| f(c)).sum::<i64>();
            let group_paused = set.and_then(|s| s.1);
            // Every waiting job must be of a kind whose duration is known.
            let ms: Option<f64> = mine
                .iter()
                .filter(|c| c.queued > 0)
                .map(|c| {
                    let batch = find(&c.kind).is_some_and(|(_, k)| k.batch);
                    (!batch && c.fresh == c.queued)
                        .then(|| usual.get(&c.kind).map(|ms| ms * c.queued as f64))
                        .flatten()
                })
                .sum();
            JobGroup {
                id: g.id.into(),
                app: g.app,
                can_disable: g.can_disable,
                paused_at: group_paused,
                disabled_at: set.and_then(|s| s.2),
                queued: sum(|c| c.queued),
                running: sum(|c| c.running),
                failed: if manager { sum(|c| c.failed) } else { 0 },
                done_today: sum(|c| c.done_today),
                eta_seconds: ms
                    .filter(|ms| *ms > 0.0 && paused.is_none() && group_paused.is_none())
                    .map(|ms| (ms / WORKERS as f64 / 1000.0).ceil() as i64),
            }
        })
        .collect();
    Ok(Activity {
        paused_at: paused,
        groups,
        downloads: crate::models::downloads(db, m).await?,
    })
}

/// The job the sidebar talks about.
#[derive(Debug, Serialize, ToSchema)]
pub struct MainJob {
    pub kind: String,
    /// How far it has come, when it says.
    pub percent: Option<i64>,
    pub eta_seconds: Option<i64>,
}

/// What the sidebar shows of the household's background work.
#[derive(Debug, Serialize, ToSchema)]
pub struct ActivityBadge {
    /// Undismissed failures; always 0 for members who don't manage the household.
    pub failed: i64,
    pub running: i64,
    pub waiting: i64,
    /// All of the household's jobs are paused.
    pub paused: bool,
    /// Models this server is downloading.
    pub downloads: i64,
    /// The longest work under way.
    pub job: Option<MainJob>,
}

pub async fn badge(
    db: &PgPool,
    m: &Models,
    household_id: Uuid,
    manager: bool,
) -> Result<ActivityBadge> {
    let hidden = hidden_kinds(db, household_id).await?;
    let (failed, running, waiting): (i64, i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE status = 'failed' AND dismissed_at IS NULL),
                count(*) FILTER (WHERE status = 'running'),
                count(*) FILTER (WHERE status = 'queued' AND paused_at IS NULL)
         FROM jobs WHERE household_id = $1 AND kind <> ALL($2)",
    )
    .bind(household_id)
    .bind(&hidden)
    .fetch_one(db)
    .await?;
    // A library run waits for its next turn between two batches: it is still the work under way.
    let job: Option<(String, i64, Option<i64>, i64)> = sqlx::query_as(
        "SELECT kind, progress_done, progress_total, active_ms FROM jobs
         WHERE household_id = $1 AND kind <> ALL($2) AND paused_at IS NULL
           AND (status = 'running' OR (status = 'queued' AND progress_total > progress_done
                                       AND run_at <= now()))
         ORDER BY coalesce(progress_total, 0) - progress_done DESC, started_at, id LIMIT 1",
    )
    .bind(household_id)
    .bind(&hidden)
    .fetch_optional(db)
    .await?;
    Ok(ActivityBadge {
        failed: if manager { failed } else { 0 },
        running,
        waiting,
        paused: paused_at(db, household_id).await?.is_some(),
        downloads: crate::models::downloads(db, m).await?.len() as i64,
        job: job.map(|(kind, done, total, active_ms)| MainJob {
            kind,
            percent: total.filter(|t| *t > 0).map(|t| (done * 100 / t).min(100)),
            eta_seconds: left_at_own_pace(done, total, active_ms),
        }),
    })
}

// ---------------------------------------------------------------- jobs

/// Which jobs to list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum JobList {
    /// Running, then waiting.
    #[default]
    Now,
    Running,
    /// Waiting for their turn, or paused.
    Waiting,
    /// Failures not dismissed (owner and admins).
    Failed,
    /// Finished, stopped or failed in the last 7 days, newest first.
    History,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct JobQuery {
    #[serde(default)]
    #[param(inline)]
    pub list: JobList,
    /// Only this kind of work (a group's id).
    pub group: Option<String>,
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
    /// The kind of work it is part of.
    #[sqlx(skip)]
    pub group: String,
    /// `queued`, `running`, `done`, `failed` or `cancelled` (stopped by a manager).
    pub status: String,
    pub attempts: i32,
    pub max_attempts: i32,
    /// Why it failed (owner and admins).
    pub last_error: Option<String>,
    /// What it works on (a file name, a document's title…), when the viewer may see it.
    pub label: Option<String>,
    /// It works on something the viewer may not see.
    pub private: bool,
    /// Held by a manager.
    pub paused_at: Option<DateTime<Utc>>,
    /// Asked to stop (`cancel`) or to pause (`pause`); it does within seconds.
    pub stop_requested: Option<String>,
    /// Items done, of `progress_total`.
    pub progress_done: i64,
    pub progress_total: Option<i64>,
    /// Time worked on it, in milliseconds, without the waits.
    pub active_ms: i64,
    /// Seconds left, about; none when unknown.
    #[sqlx(skip)]
    pub eta_seconds: Option<i64>,
    /// Whether a manager can pause it now.
    #[sqlx(skip)]
    pub can_pause: bool,
    /// Whether a manager can stop it now.
    #[sqlx(skip)]
    pub can_stop: bool,
    /// Whether a manager can run it again.
    #[sqlx(skip)]
    pub can_retry: bool,
    pub run_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// SQL that names what a job works on, for the viewer `$2`. Private items of others stay unnamed.
const LABEL: &str = "
    CASE WHEN coalesce(j.payload->>'photo_id', j.payload->>'item_id', j.payload->>'document_id',
                       j.payload->>'file_id', j.payload->>'import_id',
                       j.payload->>'translation_id', j.payload->>'mailbox_id',
                       j.payload->>'calendar_id', j.payload->>'address_book_id', '')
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
    WHEN j.kind = 'document.translate' THEN (
        SELECT d.title FROM document_translations t JOIN documents d ON d.id = t.document_id
        WHERE t.id = (j.payload->>'translation_id')::uuid AND space_visible_to(d.space_id, $2))
    WHEN j.kind = 'mailbox.poll' THEN (
        SELECT m.address FROM mailboxes m
        WHERE m.id = (j.payload->>'mailbox_id')::uuid AND m.user_id = $2)
    WHEN j.kind = 'calendar.sync' THEN (
        SELECT c.name FROM calendars c
        WHERE c.id = (j.payload->>'calendar_id')::uuid AND space_visible_to(c.space_id, $2))
    WHEN j.kind = 'contacts.sync' THEN (
        SELECT b.name FROM address_books b
        WHERE b.id = (j.payload->>'address_book_id')::uuid AND space_visible_to(b.space_id, $2))
    WHEN j.kind = 'storage.place' THEN (
        SELECT f.filename FROM files f
        WHERE f.id = (j.payload->>'file_id')::uuid AND space_visible_to(f.space_id, $2))
    WHEN j.kind = 'storage.import_scan' THEN (
        SELECT s.path FROM storage_imports s
        WHERE s.id = (j.payload->>'import_id')::uuid AND space_visible_to(s.space_id, $2))
    END";

/// Kinds whose jobs work on one thing that has a name.
const NAMED: &[&str] = &[
    "photo.thumbnail",
    "photo.analyze",
    "photo.compress",
    "inbox.process",
    "document.index",
    "document.translate",
    "mailbox.poll",
    "calendar.sync",
    "contacts.sync",
    "storage.place",
    "storage.import_scan",
];

pub async fn list(
    db: &PgPool,
    household_id: Uuid,
    viewer: Uuid,
    manager: bool,
    q: &JobQuery,
) -> Result<Vec<JobItem>> {
    let hidden = hidden_kinds(db, household_id).await?;
    let waiting = "(j.paused_at IS NULL) DESC, j.run_at, j.id";
    let (filter, order) = match q.list {
        JobList::Now => (
            "j.status IN ('queued', 'running')",
            "(j.status = 'running') DESC, j.run_at, j.id",
        ),
        JobList::Running => ("j.status = 'running'", "j.started_at, j.id"),
        JobList::Waiting => ("j.status = 'queued'", waiting),
        JobList::Failed if !manager => {
            return Err(Error::Forbidden(
                "only the owner and admins see failures".into(),
            ));
        }
        JobList::Failed => (
            "j.status = 'failed' AND j.dismissed_at IS NULL",
            "j.updated_at DESC, j.id",
        ),
        JobList::History => (
            "j.status IN ('done', 'failed', 'cancelled')
             AND j.updated_at > now() - make_interval(secs => $6)
             AND ($5::timestamptz IS NULL OR j.updated_at < $5) AND ($8 OR j.status <> 'failed')
             AND NOT (j.status = 'done' AND j.kind = ANY($10))",
            "j.updated_at DESC, j.id",
        ),
    };
    let kinds: Option<Vec<String>> = q.group.as_deref().map(|id| {
        GROUPS
            .iter()
            .filter(|g| g.id == id)
            .flat_map(|g| g.kinds.iter().map(|k| k.kind.to_string()))
            .collect()
    });
    let sql = format!(
        "SELECT x.*, x.label IS NULL AND x.kind = ANY($9) AS private FROM (
             SELECT j.id, j.kind, j.status, j.attempts, j.max_attempts,
                    CASE WHEN $8 THEN j.last_error END AS last_error,
                    {LABEL} AS label, j.paused_at, j.stop_requested, j.progress_done,
                    j.progress_total, j.active_ms, j.run_at, j.started_at, j.finished_at,
                    j.created_at, j.updated_at, row_number() OVER (ORDER BY {order}) AS n
             FROM jobs j
             WHERE j.household_id = $1 AND j.kind <> ALL($3)
               AND ($4::text[] IS NULL OR j.kind = ANY($4)) AND {filter}
             ORDER BY {order}
             LIMIT $7) x ORDER BY x.n"
    );
    let mut jobs: Vec<JobItem> = sqlx::query_as(&sql)
        .bind(household_id)
        .bind(viewer)
        .bind(&hidden)
        .bind(&kinds)
        .bind(q.before)
        .bind(HISTORY.as_secs_f64())
        .bind(q.limit.unwrap_or(50).clamp(1, 200))
        .bind(manager)
        .bind(NAMED)
        .bind(ROUTINE)
        .fetch_all(db)
        .await?;
    let usual = usual(db, household_id).await?;
    for j in &mut jobs {
        let (stop, batch) = match find(&j.kind) {
            Some((g, k)) => {
                j.group = g.id.into();
                (k.stop, k.batch)
            }
            None => (Stop::Any, false),
        };
        let (queued, running) = (j.status == "queued", j.status == "running");
        let asked = j.stop_requested.is_some();
        j.can_pause = (queued && j.paused_at.is_none()) || (running && batch && !asked);
        j.can_stop = match stop {
            Stop::Any => queued || (running && j.stop_requested.as_deref() != Some("cancel")),
            Stop::Waiting => queued,
            Stop::Never => false,
        };
        j.can_retry =
            matches!(j.status.as_str(), "failed" | "cancelled") && j.kind != portable::IMPORT_JOB;
        if queued || running {
            j.eta_seconds = left(j, &usual);
        }
    }
    Ok(jobs)
}

// ---------------------------------------------------------------- controls

/// Run a failed or stopped job again. What it works on, marked failed, waits again too (an Inbox
/// item is read again, a photo processed again), so the retry isn't skipped.
pub async fn retry(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<()> {
    let job: Option<(String, Value)> = sqlx::query_as(
        "SELECT kind, payload FROM jobs
         WHERE id = $1 AND household_id = $2 AND status IN ('failed', 'cancelled')",
    )
    .bind(id)
    .bind(household_id)
    .fetch_optional(db)
    .await?;
    let Some((kind, payload)) = job else {
        return Err(Error::NotFound("no failed job with this id".into()));
    };
    let reset = match kind.as_str() {
        portable::IMPORT_JOB => {
            return Err(Error::Conflict(
                "send the archive again to import it".into(),
            ));
        }
        inbox::PROCESS_JOB => Some((
            "UPDATE inbox_items SET status = 'processing', error = NULL
             WHERE id = $1 AND household_id = $2 AND status = 'failed'",
            "item_id",
        )),
        photos::THUMB_JOB => Some((
            "UPDATE photos SET status = 'pending'
             WHERE id = $1 AND household_id = $2 AND status = 'failed'",
            "photo_id",
        )),
        documents::INDEX_JOB => Some((
            "UPDATE documents SET status = 'pending'
             WHERE id = $1 AND household_id = $2 AND status = 'failed'",
            "document_id",
        )),
        documents::translations::JOB => Some((
            "UPDATE document_translations SET status = 'pending', updated_at = now()
             WHERE id = $1 AND household_id = $2 AND status = 'failed'",
            "translation_id",
        )),
        portable::EXPORT_JOB => Some((
            "UPDATE data_exports SET status = 'queued', error = NULL, finished_at = NULL
             WHERE id = $1 AND household_id = $2 AND status = 'failed'",
            "export_id",
        )),
        _ => None,
    };
    if let Some((sql, field)) = reset
        && let Some(item) = id_in(&payload, field)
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

fn id_in(payload: &Value, field: &str) -> Option<Uuid> {
    payload[field].as_str().and_then(|s| s.parse().ok())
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

/// Pause or resume the household's jobs. A job already running finishes; one that
/// works through many items stops after the one at hand.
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
        homy_jobs::wake(db).await?;
    }
    Ok(())
}

/// The kind and status of one of the household's jobs.
async fn one(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<(String, String)> {
    sqlx::query_as("SELECT kind, status FROM jobs WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(household_id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("job"))
}

fn over() -> Error {
    Error::Conflict("this job is over already".into())
}

/// Hold a waiting job, or one that works through many items after the one at hand.
pub async fn pause_job(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<()> {
    let (kind, status) = one(db, household_id, id).await?;
    if status == "running" && !find(&kind).is_some_and(|(_, k)| k.batch) {
        return Err(Error::Conflict(
            "this job can't be paused while it runs: it finishes soon, or stop it".into(),
        ));
    }
    let r = sqlx::query(
        "UPDATE jobs SET
                paused_at = CASE WHEN status = 'queued' THEN coalesce(paused_at, now()) END,
                stop_requested = CASE WHEN status = 'running' THEN coalesce(stop_requested, 'pause')
                                 END
         WHERE id = $1 AND household_id = $2 AND status IN ('queued', 'running')",
    )
    .bind(id)
    .bind(household_id)
    .execute(db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(over());
    }
    Ok(())
}

pub async fn resume_job(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<()> {
    one(db, household_id, id).await?;
    let r = sqlx::query(
        "UPDATE jobs SET paused_at = NULL,
                stop_requested = CASE WHEN stop_requested = 'cancel' THEN 'cancel' END
         WHERE id = $1 AND household_id = $2 AND status IN ('queued', 'running')",
    )
    .bind(id)
    .bind(household_id)
    .execute(db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(over());
    }
    Ok(homy_jobs::wake(db).await?)
}

/// Stop a job for good: at once while it waits, within seconds while it runs.
pub async fn cancel_job(db: &PgPool, storage: &Stores, household_id: Uuid, id: Uuid) -> Result<()> {
    let (kind, _) = one(db, household_id, id).await?;
    let stop = find(&kind).map_or(Stop::Any, |(_, k)| k.stop);
    if stop == Stop::Never {
        return Err(Error::Conflict(
            "this job moves files and can't be stopped: pause it instead".into(),
        ));
    }
    if cancel_waiting(db, storage, household_id, Some(id), &[kind]).await? > 0 {
        return Ok(());
    }
    if stop == Stop::Waiting {
        return Err(Error::Conflict(
            "this job can't be stopped halfway: it finishes soon".into(),
        ));
    }
    let r = sqlx::query(
        "UPDATE jobs SET stop_requested = 'cancel'
         WHERE id = $1 AND household_id = $2 AND status = 'running'",
    )
    .bind(id)
    .bind(household_id)
    .execute(db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(over());
    }
    Ok(())
}

/// Stop waiting jobs of these kinds, one or all. Returns how many.
async fn cancel_waiting(
    db: &PgPool,
    storage: &Stores,
    household_id: Uuid,
    id: Option<Uuid>,
    kinds: &[String],
) -> Result<usize> {
    let gone: Vec<(String, Value)> = sqlx::query_as(
        "UPDATE jobs SET status = 'cancelled', finished_at = now(), paused_at = NULL,
                last_error = NULL
         WHERE household_id = $1 AND ($2::uuid IS NULL OR id = $2) AND kind = ANY($3)
           AND status = 'queued'
         RETURNING kind, payload",
    )
    .bind(household_id)
    .bind(id)
    .bind(kinds)
    .fetch_all(db)
    .await?;
    for (kind, payload) in &gone {
        stopped(db, storage, kind, payload).await?;
    }
    Ok(gone.len())
}

/// A job was stopped: what it worked on isn't being processed any more. It reads as failed, and
/// running the job again takes it up.
pub async fn stopped(db: &PgPool, storage: &Stores, kind: &str, payload: &Value) -> Result<()> {
    let id = |field| id_in(payload, field);
    match kind {
        inbox::PROCESS_JOB => match id("item_id") {
            Some(i) => inbox::mark_failed(db, i, "Stopped").await,
            None => Ok(()),
        },
        photos::THUMB_JOB => match id("photo_id") {
            Some(i) => photos::mark_failed(db, i).await,
            None => Ok(()),
        },
        documents::INDEX_JOB => match id("document_id") {
            Some(i) => documents::mark_failed(db, i).await,
            None => Ok(()),
        },
        documents::translations::JOB => match id("translation_id") {
            Some(i) => documents::translations::mark_failed(db, i).await,
            None => Ok(()),
        },
        import::SCAN_JOB => match id("import_id") {
            Some(i) => import::stopped(db, i).await,
            None => Ok(()),
        },
        portable::EXPORT_JOB => match id("export_id") {
            Some(i) => portable::export::stopped(db, storage, i).await,
            None => Ok(()),
        },
        portable::IMPORT_JOB => match id("import_id") {
            Some(i) => portable::import::stopped(db, storage, i).await,
            None => Ok(()),
        },
        _ => Ok(()),
    }
}

/// Changes to a kind of work; what is left out stays.
#[derive(Debug, Clone, Copy, Default, Deserialize, ToSchema)]
pub struct JobGroupInput {
    /// Its jobs wait while paused.
    pub paused: Option<bool>,
    /// Turned off, nothing new is queued and its jobs stop; turned on, it catches up.
    pub enabled: Option<bool>,
}

pub struct Services<'a> {
    pub db: &'a PgPool,
    pub storage: &'a Stores,
    pub ai: &'a AiDefaults,
    pub models: &'a Models,
}

pub async fn set_group(
    s: &Services<'_>,
    household_id: Uuid,
    user_id: Uuid,
    group: &str,
    input: JobGroupInput,
) -> Result<()> {
    let hidden = hidden_kinds(s.db, household_id).await?;
    let g = GROUPS
        .iter()
        .find(|g| g.id == group && !hidden.iter().any(|h| h == g.kinds[0].kind))
        .ok_or_else(|| Error::not_found("kind of work"))?;
    if input.enabled == Some(false) && !g.can_disable {
        return Err(Error::validation(
            "Homy needs this kind of work: it can be paused, not turned off",
        ));
    }
    let kinds: Vec<String> = g.kinds.iter().map(|k| k.kind.to_string()).collect();
    let was_off: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM job_kind_settings
                        WHERE household_id = $1 AND kind = ANY($2) AND disabled_at IS NOT NULL)",
    )
    .bind(household_id)
    .bind(&kinds)
    .fetch_one(s.db)
    .await?;
    sqlx::query(
        "INSERT INTO job_kind_settings AS k (household_id, kind, paused_at, disabled_at, updated_by)
         SELECT $1, kind, CASE WHEN $3 THEN now() END, CASE WHEN NOT $4 THEN now() END, $5
         FROM unnest($2::text[]) AS kind
         ON CONFLICT (household_id, kind) DO UPDATE SET
            paused_at = CASE WHEN $3 IS NULL THEN k.paused_at
                             WHEN $3 THEN coalesce(k.paused_at, now()) END,
            disabled_at = CASE WHEN $4 IS NULL THEN k.disabled_at
                               WHEN NOT $4 THEN coalesce(k.disabled_at, now()) END,
            updated_by = $5",
    )
    .bind(household_id)
    .bind(&kinds)
    .bind(input.paused)
    .bind(input.enabled)
    .bind(user_id)
    .execute(s.db)
    .await?;
    if input.enabled == Some(false) {
        cancel_waiting(s.db, s.storage, household_id, None, &kinds).await?;
        // The rest finishes: stopped halfway, it would leave things half done.
        let stoppable: Vec<&str> = g
            .kinds
            .iter()
            .filter(|k| k.stop == Stop::Any)
            .map(|k| k.kind)
            .collect();
        sqlx::query(
            "UPDATE jobs SET stop_requested = 'cancel'
             WHERE household_id = $1 AND kind = ANY($2) AND status = 'running'",
        )
        .bind(household_id)
        .bind(&stoppable)
        .execute(s.db)
        .await?;
    }
    if input.enabled == Some(true) && was_off {
        catch_up(s, household_id, g.id).await?;
    }
    if input.paused == Some(false) {
        homy_jobs::wake(s.db).await?;
    }
    Ok(())
}

/// Queue what was skipped while a kind of work was off. The rest (mail, calendars, contacts, folders
/// of a storage) is looked at again on its own schedule.
async fn catch_up(s: &Services<'_>, household_id: Uuid, group: &str) -> Result<()> {
    match group {
        "photo_analysis" => {
            analysis::backfill(s.db, household_id).await?;
            analysis::faces_back_all(s.db, household_id).await
        }
        // Only when the household stores photos compressed.
        "photo_compression" => match compression::start_library(s.db, household_id).await {
            Err(Error::Validation(_)) => Ok(()),
            r => r,
        },
        "document_meaning" => {
            documents::meaning::backfill(s.db, household_id, s.ai, s.models).await
        }
        "document_text_layers" => {
            if documents::text_layers::local_ocr(s.db, household_id, s.ai, s.models).await? {
                documents::text_layers::backfill(s.db, household_id).await?;
            }
            Ok(())
        }
        "transactions" => accounts::queue_categorize(s.db, household_id).await,
        _ => Ok(()),
    }
}

/// Forget old finished jobs and dismissed failures.
pub async fn cleanup(db: &PgPool) -> Result<u64> {
    Ok(homy_jobs::cleanup(db, HISTORY, DISMISSED).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_and_groups_are_listed_once() {
        let mut kinds: Vec<_> = GROUPS
            .iter()
            .flat_map(|g| g.kinds.iter().map(|k| k.kind))
            .collect();
        let n = kinds.len();
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds.len(), n);
        // Turning a kind of work off stops its waiting jobs, so every one of them must allow it.
        for g in GROUPS.iter().filter(|g| g.can_disable) {
            assert!(g.kinds.iter().all(|k| k.stop != Stop::Never), "{}", g.id);
        }
        for named in NAMED {
            assert!(find(named).is_some(), "{named}");
        }
    }

    #[test]
    fn estimates_need_enough_to_go_by() {
        // 10 of 40 in 20 s: 2 s each, 30 left.
        assert_eq!(left_at_own_pace(10, Some(40), 20_000), Some(60));
        assert_eq!(left_at_own_pace(2, Some(40), 20_000), None);
        assert_eq!(left_at_own_pace(10, Some(40), 1_000), None);
        assert_eq!(left_at_own_pace(10, None, 20_000), None);
        assert_eq!(left_at_own_pace(40, Some(40), 20_000), Some(0));
    }
}
