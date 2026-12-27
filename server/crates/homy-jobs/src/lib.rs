//! Durable background jobs on Postgres (`FOR UPDATE SKIP LOCKED`).

mod ctx;

pub use ctx::{JobCtx, blocking, current, killed};

use async_trait::async_trait;
use ctx::CURRENT;
use homy_logs::{Ctx, Data, Entry, Level, Logs};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use uuid::Uuid;

/// Postgres channel used to wake workers when a job is enqueued.
pub const CHANNEL: &str = "homy_jobs";
/// How long a running job may go without a heartbeat before another worker takes it over.
pub const DEFAULT_LEASE: Duration = Duration::from_secs(60);
/// How often a running job renews its lock, saves its progress and learns it must stop.
pub const HEARTBEAT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, FromRow)]
pub struct Job {
    pub id: Uuid,
    pub household_id: Option<Uuid>,
    pub kind: String,
    pub payload: Value,
    /// Attempts so far, including the current one.
    pub attempts: i32,
    pub max_attempts: i32,
    /// This run of the job: only its holder can finish it.
    pub claim_id: Option<Uuid>,
    /// Items done in earlier turns of a job that runs in batches.
    pub progress_done: i64,
    pub progress_total: Option<i64>,
    /// The action that queued it, and the member who did it.
    pub trace_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
}

const JOB: &str = "id, household_id, kind, payload, attempts, max_attempts, claim_id, progress_done, progress_total, trace_id, user_id";

#[derive(Debug, Clone)]
pub struct NewJob {
    pub kind: String,
    pub household_id: Option<Uuid>,
    pub payload: Value,
    pub max_attempts: i32,
    pub delay: Duration,
    pub requested: bool,
}

impl NewJob {
    pub fn new(kind: impl Into<String>, payload: Value) -> Self {
        Self {
            kind: kind.into(),
            household_id: None,
            payload,
            max_attempts: 5,
            delay: Duration::ZERO,
            requested: false,
        }
    }

    pub fn household(mut self, id: Uuid) -> Self {
        self.household_id = Some(id);
        self
    }

    pub fn max_attempts(mut self, n: i32) -> Self {
        self.max_attempts = n.max(1);
        self
    }

    pub fn delay(mut self, d: Duration) -> Self {
        self.delay = d;
        self
    }

    /// A member asked for exactly this: it runs even when the household turned its kind off.
    pub fn requested(mut self) -> Self {
        self.requested = true;
        self
    }
}

/// Insert a job and wake the workers. Works inside a transaction too. `None` when the household
/// turned this kind of job off: nothing is queued.
pub async fn enqueue<'e, E>(db: E, job: NewJob) -> sqlx::Result<Option<Uuid>>
where
    E: sqlx::PgExecutor<'e>,
{
    // The logs of the job go on those of the action that queued it.
    let by = homy_logs::current().map(|c| c.data()).unwrap_or_default();
    let id: Option<(Uuid, String)> = sqlx::query_as(
        "WITH j AS (
            INSERT INTO jobs (id, household_id, kind, payload, max_attempts, run_at, trace_id,
                              user_id)
            SELECT $1, $2, $3, $4, $5, now() + make_interval(secs => $6), $9, $10
            WHERE $8 OR NOT EXISTS (
                SELECT 1 FROM job_kind_settings k
                WHERE k.household_id = $2 AND k.kind = $3 AND k.disabled_at IS NOT NULL)
            RETURNING id
         )
         SELECT id, pg_notify($7, id::text)::text FROM j",
    )
    .bind(Uuid::now_v7())
    .bind(job.household_id)
    .bind(&job.kind)
    .bind(&job.payload)
    .bind(job.max_attempts)
    .bind(job.delay.as_secs_f64())
    .bind(CHANNEL)
    .bind(job.requested)
    .bind(by.trace_id)
    .bind(by.user_id)
    .fetch_optional(db)
    .await?;
    Ok(id.map(|(id, _)| id))
}

/// SQL that is true while repeated work may be queued for one thing: its kind isn't paused or off,
/// nor the household paused, and no job for it waits or runs already. `household` and `id` are SQL
/// expressions, `field` the thing's id in the payload.
pub fn may_queue(kind: &str, household: &str, field: &str, id: &str) -> String {
    format!(
        "(NOT EXISTS (SELECT 1 FROM households h
                      WHERE h.id = {household} AND h.jobs_paused_at IS NOT NULL)
          AND NOT EXISTS (SELECT 1 FROM job_kind_settings k
                          WHERE k.household_id = {household} AND k.kind = '{kind}'
                            AND (k.paused_at IS NOT NULL OR k.disabled_at IS NOT NULL))
          AND NOT EXISTS (SELECT 1 FROM jobs j
                          WHERE j.household_id = {household} AND j.kind = '{kind}'
                            AND j.status IN ('queued', 'running')
                            AND j.payload->>'{field}' = {id}::text))"
    )
}

/// Put the jobs a stopped or crashed server left running back in the queue, before this one's workers
/// start: they go on at once, and count as queued for whoever would queue them again. Jobs on their
/// last attempt, or asked to stop, are left to [`claim`], which gives up on them.
pub async fn recover(db: &PgPool) -> sqlx::Result<u64> {
    let r = sqlx::query(
        "UPDATE jobs SET status = 'queued', locked_at = NULL, claim_id = NULL, run_at = now(),
                paused_at = CASE WHEN stop_requested = 'pause' THEN now() END, stop_requested = NULL
         WHERE status = 'running' AND attempts < max_attempts
           AND stop_requested IS DISTINCT FROM 'cancel'",
    )
    .execute(db)
    .await?;
    Ok(r.rows_affected())
}

/// Wake the workers: something that waited may run now.
pub async fn wake(db: &PgPool) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_notify($1, '')")
        .bind(CHANNEL)
        .execute(db)
        .await?;
    Ok(())
}

/// Whether the household `j` belongs to paused everything, or this kind of job.
const HELD: &str = "(EXISTS (SELECT 1 FROM households h
                            WHERE h.id = j.household_id AND h.jobs_paused_at IS NOT NULL)
                  OR EXISTS (SELECT 1 FROM job_kind_settings k
                            WHERE k.household_id = j.household_id AND k.kind = j.kind
                              AND k.paused_at IS NOT NULL))";

/// Claim the next due job (or one whose worker is gone). Paused jobs, and jobs of a kind or a
/// household that is paused, wait.
pub async fn claim(db: &PgPool, lease: Duration) -> sqlx::Result<Option<Job>> {
    // Running jobs that crashed on their last attempt are given up on.
    sqlx::query(
        "UPDATE jobs SET status = 'failed', locked_at = NULL, finished_at = now(),
                last_error = coalesce(last_error, 'lease expired')
         WHERE status = 'running' AND attempts >= max_attempts
           AND stop_requested IS DISTINCT FROM 'cancel'
           AND locked_at < now() - make_interval(secs => $1)",
    )
    .bind(lease.as_secs_f64())
    .execute(db)
    .await?;
    sqlx::query_as::<_, Job>(&format!(
        "UPDATE jobs SET status = 'running', locked_at = now(), attempts = attempts + 1,
                claim_id = gen_random_uuid(), started_at = coalesce(started_at, now())
         WHERE id = (
            SELECT id FROM jobs j
            WHERE ((status = 'queued' AND run_at <= now())
                   OR (status = 'running' AND locked_at < now() - make_interval(secs => $1)
                       AND stop_requested IS DISTINCT FROM 'cancel'))
              AND paused_at IS NULL AND NOT {HELD}
            ORDER BY run_at
            LIMIT 1
            FOR UPDATE SKIP LOCKED
         )
         RETURNING {JOB}"
    ))
    .bind(lease.as_secs_f64())
    .fetch_optional(db)
    .await
}

/// Running jobs asked to stop whose worker is gone: stopped now, and returned.
async fn cancel_stale(db: &PgPool, lease: Duration) -> sqlx::Result<Vec<Job>> {
    sqlx::query_as(&format!(
        "UPDATE jobs SET status = 'cancelled', locked_at = NULL, finished_at = now(),
                stop_requested = NULL, last_error = NULL
         WHERE status = 'running' AND stop_requested = 'cancel'
           AND locked_at < now() - make_interval(secs => $1)
         RETURNING {JOB}"
    ))
    .bind(lease.as_secs_f64())
    .fetch_all(db)
    .await
}

/// What a running job learns from its heartbeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Beat {
    GoOn,
    /// Stop after the item at hand and wait.
    Pause,
    /// Stop now, for good.
    Cancel,
    /// Another worker has it, or it is gone.
    Lost,
}

async fn beat(db: &PgPool, job: &Job, ctx: &JobCtx, worked: Duration) -> sqlx::Result<Beat> {
    let (done, total) = ctx.progress();
    let row: Option<(Option<String>, bool)> = sqlx::query_as(&format!(
        "UPDATE jobs j SET locked_at = now(), progress_done = $3, progress_total = $4,
                active_ms = active_ms + $5
         WHERE id = $1 AND claim_id = $2 AND status = 'running'
         RETURNING stop_requested, {HELD}"
    ))
    .bind(job.id)
    .bind(job.claim_id)
    .bind(done)
    .bind(total)
    .bind(worked.as_millis() as i64)
    .fetch_optional(db)
    .await?;
    Ok(match row {
        None => Beat::Lost,
        Some((Some(s), _)) if s == "cancel" => Beat::Cancel,
        Some((Some(_), _)) | Some((None, true)) => Beat::Pause,
        Some((None, false)) => Beat::GoOn,
    })
}

/// How a run of a job ended.
enum End<'a> {
    Done,
    Cancelled,
    /// Back in the queue with this payload, its progress kept.
    Again(&'a Value),
    Failed(&'a str, Duration),
}

/// Record how a run ended, unless the job was taken over. Returns the job's new status.
async fn finish(
    db: &PgPool,
    job: &Job,
    ctx: &JobCtx,
    worked: Duration,
    end: End<'_>,
) -> sqlx::Result<Option<String>> {
    let (done, total) = ctx.progress();
    let (status, error, payload, wait) = match end {
        End::Done => ("done", None, None, Duration::ZERO),
        End::Cancelled => ("cancelled", None, None, Duration::ZERO),
        End::Again(p) => ("again", None, Some(p), Duration::ZERO),
        End::Failed(e, _) if job.attempts >= job.max_attempts => {
            ("failed", Some(e), None, Duration::ZERO)
        }
        End::Failed(e, first) => ("retry", Some(e), None, backoff_from(first, job.attempts)),
    };
    // A job asked to stop doesn't go back in the queue, and one that goes on isn't doubled when
    // the same work was queued meanwhile.
    sqlx::query_scalar(
        "WITH n AS (
            SELECT CASE
                WHEN $3 IN ('again', 'retry', 'failed') AND j.stop_requested = 'cancel'
                    THEN 'cancelled'
                WHEN $3 = 'again' AND EXISTS (
                    SELECT 1 FROM jobs o WHERE o.kind = j.kind AND o.status = 'queued'
                      AND o.household_id IS NOT DISTINCT FROM j.household_id AND o.payload = $5)
                    THEN 'done'
                WHEN $3 IN ('again', 'retry') THEN 'queued'
                ELSE $3 END AS status
            FROM jobs j WHERE id = $1 FOR UPDATE)
         UPDATE jobs j SET status = n.status, locked_at = NULL, last_error = $4,
                payload = coalesce($5, j.payload),
                attempts = CASE WHEN $3 = 'again' THEN 0 ELSE j.attempts END,
                run_at = CASE WHEN n.status = 'queued'
                              THEN now() + make_interval(secs => $6) ELSE j.run_at END,
                paused_at = CASE WHEN n.status = 'queued' AND j.stop_requested = 'pause'
                                 THEN now() END,
                stop_requested = NULL,
                finished_at = CASE WHEN n.status <> 'queued' THEN now() END,
                progress_done = $7, progress_total = $8, active_ms = active_ms + $9
         FROM n WHERE j.id = $1 AND j.claim_id = $2 AND j.status = 'running'
         RETURNING j.status",
    )
    .bind(job.id)
    .bind(job.claim_id)
    .bind(status)
    .bind(error)
    .bind(payload)
    .bind(wait.as_secs_f64())
    .bind(done)
    .bind(total)
    .bind(worked.as_millis() as i64)
    .fetch_optional(db)
    .await
}

/// Queue a failed or stopped job again, from its first attempt. Returns whether it was one.
pub async fn retry(db: &PgPool, household_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE jobs SET status = 'queued', attempts = 0, run_at = now(), locked_at = NULL,
                dismissed_at = NULL, started_at = NULL, finished_at = NULL, active_ms = 0,
                progress_done = 0, progress_total = NULL, last_error = NULL
         WHERE id = $1 AND household_id = $2 AND status IN ('failed', 'cancelled')",
    )
    .bind(id)
    .bind(household_id)
    .execute(db)
    .await?;
    if r.rows_affected() > 0 {
        wake(db).await?;
    }
    Ok(r.rows_affected() > 0)
}

/// Forget finished and stopped jobs after `done_after` and dismissed failures after
/// `dismissed_after`. Returns how many were deleted.
pub async fn cleanup(
    db: &PgPool,
    done_after: Duration,
    dismissed_after: Duration,
) -> sqlx::Result<u64> {
    let r = sqlx::query(
        "DELETE FROM jobs
         WHERE (status IN ('done', 'cancelled')
                AND updated_at < now() - make_interval(secs => $1))
            OR (status = 'failed' AND dismissed_at < now() - make_interval(secs => $2))",
    )
    .bind(done_after.as_secs_f64())
    .bind(dismissed_after.as_secs_f64())
    .execute(db)
    .await?;
    Ok(r.rows_affected())
}

/// The wait before the first retry, unless the worker sets its own.
pub const DEFAULT_RETRY: Duration = Duration::from_secs(30);

/// Backoff before the next attempt: 30s · 2^(attempts-1), capped at one hour.
pub fn backoff(attempts: i32) -> Duration {
    backoff_from(DEFAULT_RETRY, attempts)
}

/// Backoff before the next attempt: `first` · 2^(attempts-1), capped at one hour.
pub fn backoff_from(first: Duration, attempts: i32) -> Duration {
    let exp = attempts.saturating_sub(1).clamp(0, 16) as u32;
    Duration::from_secs((first.as_secs().max(1) << exp).min(3600))
}

/// What a handler gives back.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Done,
    /// This turn is over and work is left: the same job goes to the back of the queue with this
    /// payload, so that others get their turn and members see one job for all of it.
    Again(Value),
}

impl From<()> for Outcome {
    fn from((): ()) -> Self {
        Outcome::Done
    }
}

#[async_trait]
pub trait Handler: Send + Sync {
    async fn run(&self, job: &Job) -> Result<Outcome, String>;
}

#[async_trait]
impl<F, Fut, O> Handler for F
where
    F: Fn(Job) -> Fut + Send + Sync,
    Fut: std::future::Future<Output = Result<O, String>> + Send,
    O: Into<Outcome>,
{
    async fn run(&self, job: &Job) -> Result<Outcome, String> {
        (self)(job.clone()).await.map(Into::into)
    }
}

/// Told of each job stopped while it ran, to put what it worked on in a state that isn't
/// "being processed".
#[async_trait]
pub trait OnStopped: Send + Sync {
    async fn stopped(&self, job: &Job);
}

struct AbortOnDrop<T>(tokio::task::JoinHandle<T>);

impl<T> Drop for AbortOnDrop<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Runs registered handlers for claimed jobs.
#[derive(Clone)]
pub struct Worker {
    db: PgPool,
    handlers: Arc<HashMap<String, Arc<dyn Handler>>>,
    stopped: Option<Arc<dyn OnStopped>>,
    lease: Duration,
    heartbeat: Duration,
    retry: Duration,
    logs: Logs,
    app_of: fn(&str) -> Option<&'static str>,
}

pub struct WorkerBuilder {
    db: PgPool,
    handlers: HashMap<String, Arc<dyn Handler>>,
    stopped: Option<Arc<dyn OnStopped>>,
    lease: Duration,
    heartbeat: Duration,
    retry: Duration,
    logs: Logs,
    app_of: fn(&str) -> Option<&'static str>,
}

impl Worker {
    pub fn builder(db: PgPool) -> WorkerBuilder {
        WorkerBuilder {
            db,
            handlers: HashMap::new(),
            stopped: None,
            lease: DEFAULT_LEASE,
            heartbeat: HEARTBEAT,
            retry: DEFAULT_RETRY,
            logs: Logs::off(),
            app_of: |_| None,
        }
    }

    /// The kinds this worker runs.
    pub fn kinds(&self) -> impl Iterator<Item = &str> {
        self.handlers.keys().map(String::as_str)
    }

    /// Claim and run one job. Returns `false` when nothing was due.
    pub async fn run_once(&self) -> sqlx::Result<bool> {
        let Some(job) = self.next().await? else {
            return Ok(false);
        };
        self.execute(job).await?;
        Ok(true)
    }

    async fn next(&self) -> sqlx::Result<Option<Job>> {
        for job in cancel_stale(&self.db, self.lease).await? {
            homy_logs::scope(self.action(&job), self.tell_stopped(&job)).await;
        }
        claim(&self.db, self.lease).await
    }

    async fn tell_stopped(&self, job: &Job) {
        Entry::new(
            Level::Info,
            "job.stopped",
            format!("{} was stopped", job.kind),
        )
        .record();
        if let Some(hook) = &self.stopped {
            hook.stopped(job).await;
        }
    }

    /// Whose work the job is, for the logs.
    fn action(&self, job: &Job) -> Ctx {
        // What it works on: the first id in its payload.
        let item = job.payload.as_object().and_then(|o| {
            o.iter()
                .filter(|(k, _)| k.ends_with("_id"))
                .find_map(|(_, v)| v.as_str()?.parse().ok())
        });
        Ctx::new(
            &self.logs,
            Data {
                trace_id: job.trace_id,
                source: Some("job"),
                household_id: job.household_id,
                user_id: job.user_id,
                app: (self.app_of)(&job.kind),
                route: Some(job.kind.clone()),
                job_id: Some(job.id),
                item_id: item,
                ..Data::default()
            },
        )
    }

    async fn execute(&self, job: Job) -> sqlx::Result<()> {
        homy_logs::scope(self.action(&job), self.execute_job(job)).await
    }

    async fn execute_job(&self, job: Job) -> sqlx::Result<()> {
        let ctx = JobCtx::of(&job);
        let began = Instant::now();
        Entry::new(Level::Info, "job.started", &job.kind)
            .with("attempt", job.attempts)
            .record();
        let mut worked = Instant::now();
        let result = match self.handlers.get(&job.kind).cloned() {
            None => Err(format!("no handler for job kind {}", job.kind)),
            Some(handler) => {
                let (j, c) = (job.clone(), ctx.clone());
                // Its own task, so that a job that keeps a thread busy still gets its heartbeats.
                let mut task = AbortOnDrop(homy_logs::spawn(
                    CURRENT.scope(c, async move { handler.run(&j).await }),
                ));
                let mut tick = tokio::time::interval(self.heartbeat);
                tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                tick.tick().await;
                loop {
                    tokio::select! {
                        r = &mut task.0 => break match r {
                            Ok(r) => r,
                            Err(e) if e.is_cancelled() => {
                                let end = End::Cancelled;
                                if finish(&self.db, &job, &ctx, worked.elapsed(), end).await?.is_some() {
                                    self.tell_stopped(&job).await;
                                }
                                return Ok(());
                            }
                            Err(e) => Err(format!("the job crashed: {e}")),
                        },
                        _ = tick.tick() => {
                            match beat(&self.db, &job, &ctx, worked.elapsed()).await {
                                Ok(b) => {
                                    worked = Instant::now();
                                    match b {
                                        Beat::GoOn => ctx.0.pause.store(false, Ordering::Relaxed),
                                        Beat::Pause => ctx.0.pause.store(true, Ordering::Relaxed),
                                        // First the task, so that it doesn't see its programs
                                        // being killed as a failure to record.
                                        Beat::Cancel | Beat::Lost => {
                                            task.0.abort();
                                            ctx.0.kill.store(true, Ordering::Relaxed);
                                        }
                                    }
                                }
                                Err(e) => tracing::warn!(job = %job.id, "job heartbeat: {e}"),
                            }
                        }
                    }
                }
            }
        };
        let end = match &result {
            Ok(Outcome::Done) => End::Done,
            Ok(Outcome::Again(payload)) => End::Again(payload),
            Err(e) => End::Failed(e, self.retry),
        };
        let status = finish(&self.db, &job, &ctx, worked.elapsed(), end).await?;
        let entry = match (&result, status.as_deref()) {
            (_, Some("cancelled")) => None,
            // Its last attempt.
            (Err(e), Some("failed")) => Some(
                Entry::new(
                    Level::Error,
                    "job.failed",
                    format!("{} failed: {e}", job.kind),
                )
                .code("job_failed"),
            ),
            (Err(e), _) => Some(
                Entry::new(
                    Level::Warn,
                    "job.retry",
                    format!("{} failed, trying again: {e}", job.kind),
                )
                .code("job_retry"),
            ),
            (Ok(_), _) => Some(Entry::new(Level::Info, "job.done", &job.kind)),
        };
        if let Some(e) = entry {
            e.took(began.elapsed())
                .with("attempt", job.attempts)
                .with("max_attempts", job.max_attempts)
                .record();
        }
        if status.as_deref() == Some("cancelled") {
            self.tell_stopped(&job).await;
        }
        Ok(())
    }

    /// Run forever: poll every `poll`, wake on `pg_notify`, at most `concurrency` jobs at once.
    pub fn spawn(self, concurrency: usize, poll: Duration) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut listener = match sqlx::postgres::PgListener::connect_with(&self.db).await {
                Ok(mut l) => match l.listen(CHANNEL).await {
                    Ok(()) => Some(l),
                    Err(e) => {
                        tracing::warn!("job listener unavailable: {e}");
                        None
                    }
                },
                Err(e) => {
                    tracing::warn!("job listener unavailable: {e}");
                    None
                }
            };
            let permits = Arc::new(Semaphore::new(concurrency.max(1)));
            loop {
                // The server is shutting down.
                if self.db.is_closed() {
                    return;
                }
                // Drain due jobs while permits are available.
                loop {
                    let Ok(permit) = permits.clone().try_acquire_owned() else {
                        break;
                    };
                    match self.next().await {
                        Ok(Some(job)) => {
                            let w = self.clone();
                            tokio::spawn(async move {
                                if let Err(e) = w.execute(job).await {
                                    tracing::error!("job bookkeeping failed: {e}");
                                }
                                drop(permit);
                            });
                        }
                        Ok(None) => break,
                        Err(e) => {
                            tracing::error!("job claim failed: {e}");
                            break;
                        }
                    }
                }
                match listener.as_mut() {
                    Some(l) => {
                        // An error comes back at once (database gone): wait as without one.
                        if let Ok(Err(e)) = tokio::time::timeout(poll, l.recv()).await {
                            tracing::warn!("job listener: {e}");
                            tokio::time::sleep(poll).await;
                        }
                    }
                    None => tokio::time::sleep(poll).await,
                }
            }
        })
    }
}

impl WorkerBuilder {
    /// Keep what jobs do in `logs`; `app_of` names the app a kind of job belongs to.
    pub fn logs(mut self, logs: Logs, app_of: fn(&str) -> Option<&'static str>) -> Self {
        self.logs = logs;
        self.app_of = app_of;
        self
    }

    pub fn handler(mut self, kind: impl Into<String>, handler: impl Handler + 'static) -> Self {
        self.handlers.insert(kind.into(), Arc::new(handler));
        self
    }

    /// Told of each job that was stopped while it ran.
    pub fn on_stopped(mut self, hook: impl OnStopped + 'static) -> Self {
        self.stopped = Some(Arc::new(hook));
        self
    }

    /// How often running jobs renew their lock; well under the lease.
    pub fn heartbeat(mut self, every: Duration) -> Self {
        self.heartbeat = every;
        self
    }

    pub fn lease(mut self, lease: Duration) -> Self {
        self.lease = lease;
        self
    }

    /// The wait before a failed job's first retry; each next one waits twice as long.
    pub fn retry(mut self, first: Duration) -> Self {
        self.retry = first;
        self
    }

    pub fn build(self) -> Worker {
        Worker {
            db: self.db,
            handlers: Arc::new(self.handlers),
            stopped: self.stopped,
            lease: self.lease,
            heartbeat: self.heartbeat,
            retry: self.retry,
            logs: self.logs,
            app_of: self.app_of,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_and_caps() {
        assert_eq!(backoff(1), Duration::from_secs(30));
        assert_eq!(backoff(2), Duration::from_secs(60));
        assert_eq!(backoff(4), Duration::from_secs(240));
        assert_eq!(backoff(20), Duration::from_secs(3600));
    }
}
