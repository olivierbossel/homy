//! Durable background jobs on Postgres (`FOR UPDATE SKIP LOCKED`).

use async_trait::async_trait;
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use uuid::Uuid;

/// Postgres channel used to wake workers when a job is enqueued.
pub const CHANNEL: &str = "homy_jobs";
/// How long a running job may stay locked before another worker can reclaim it.
pub const DEFAULT_LEASE: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, FromRow)]
pub struct Job {
    pub id: Uuid,
    pub household_id: Option<Uuid>,
    pub kind: String,
    pub payload: Value,
    /// Attempts so far, including the current one.
    pub attempts: i32,
    pub max_attempts: i32,
}

#[derive(Debug, Clone)]
pub struct NewJob {
    pub kind: String,
    pub household_id: Option<Uuid>,
    pub payload: Value,
    pub max_attempts: i32,
    pub delay: Duration,
}

impl NewJob {
    pub fn new(kind: impl Into<String>, payload: Value) -> Self {
        Self {
            kind: kind.into(),
            household_id: None,
            payload,
            max_attempts: 5,
            delay: Duration::ZERO,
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
}

/// Insert a job and wake the workers. Works inside a transaction too.
pub async fn enqueue<'e, E>(db: E, job: NewJob) -> sqlx::Result<Uuid>
where
    E: sqlx::PgExecutor<'e>,
{
    let id = Uuid::now_v7();
    sqlx::query(
        "WITH j AS (
            INSERT INTO jobs (id, household_id, kind, payload, max_attempts, run_at)
            VALUES ($1, $2, $3, $4, $5, now() + make_interval(secs => $6))
            RETURNING id
         )
         SELECT pg_notify($7, id::text) FROM j",
    )
    .bind(id)
    .bind(job.household_id)
    .bind(&job.kind)
    .bind(&job.payload)
    .bind(job.max_attempts)
    .bind(job.delay.as_secs_f64())
    .bind(CHANNEL)
    .execute(db)
    .await?;
    Ok(id)
}

/// Claim the next due job (or one whose lease expired). Jobs of a paused household wait.
pub async fn claim(db: &PgPool, lease: Duration) -> sqlx::Result<Option<Job>> {
    // Running jobs that crashed on their last attempt are given up on.
    sqlx::query(
        "UPDATE jobs SET status = 'failed', locked_at = NULL,
                last_error = coalesce(last_error, 'lease expired')
         WHERE status = 'running' AND attempts >= max_attempts
           AND locked_at < now() - make_interval(secs => $1)",
    )
    .bind(lease.as_secs_f64())
    .execute(db)
    .await?;
    sqlx::query_as::<_, Job>(
        "UPDATE jobs SET status = 'running', locked_at = now(), attempts = attempts + 1
         WHERE id = (
            SELECT id FROM jobs
            WHERE ((status = 'queued' AND run_at <= now())
                   OR (status = 'running' AND locked_at < now() - make_interval(secs => $1)))
              AND (household_id IS NULL OR household_id NOT IN (
                    SELECT id FROM households WHERE jobs_paused_at IS NOT NULL))
            ORDER BY run_at
            LIMIT 1
            FOR UPDATE SKIP LOCKED
         )
         RETURNING id, household_id, kind, payload, attempts, max_attempts",
    )
    .bind(lease.as_secs_f64())
    .fetch_optional(db)
    .await
}

pub async fn complete(db: &PgPool, id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE jobs SET status = 'done', locked_at = NULL, last_error = NULL WHERE id = $1",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

/// Queue a failed job again, from its first attempt. Returns whether it was failed.
pub async fn retry(db: &PgPool, household_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE jobs SET status = 'queued', attempts = 0, run_at = now(), locked_at = NULL,
                dismissed_at = NULL
         WHERE id = $1 AND household_id = $2 AND status = 'failed'",
    )
    .bind(id)
    .bind(household_id)
    .execute(db)
    .await?;
    if r.rows_affected() > 0 {
        sqlx::query("SELECT pg_notify($1, $2)")
            .bind(CHANNEL)
            .bind(id.to_string())
            .execute(db)
            .await?;
    }
    Ok(r.rows_affected() > 0)
}

/// Forget finished jobs after `done_after` and dismissed failures after `dismissed_after`.
/// Returns how many were deleted.
pub async fn cleanup(
    db: &PgPool,
    done_after: Duration,
    dismissed_after: Duration,
) -> sqlx::Result<u64> {
    let r = sqlx::query(
        "DELETE FROM jobs
         WHERE (status = 'done' AND updated_at < now() - make_interval(secs => $1))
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

/// Record a failure: re-queue with backoff, or mark failed when attempts are exhausted.
pub async fn fail(db: &PgPool, job: &Job, error: &str) -> sqlx::Result<()> {
    fail_with(db, job, error, DEFAULT_RETRY).await
}

/// [`fail`], with `first` as the wait before the first retry.
pub async fn fail_with(db: &PgPool, job: &Job, error: &str, first: Duration) -> sqlx::Result<()> {
    if job.attempts >= job.max_attempts {
        sqlx::query(
            "UPDATE jobs SET status = 'failed', locked_at = NULL, last_error = $2 WHERE id = $1",
        )
        .bind(job.id)
        .bind(error)
        .execute(db)
        .await?;
    } else {
        sqlx::query(
            "UPDATE jobs SET status = 'queued', locked_at = NULL, last_error = $2,
                    run_at = now() + make_interval(secs => $3)
             WHERE id = $1",
        )
        .bind(job.id)
        .bind(error)
        .bind(backoff_from(first, job.attempts).as_secs_f64())
        .execute(db)
        .await?;
    }
    Ok(())
}

#[async_trait]
pub trait Handler: Send + Sync {
    async fn run(&self, job: &Job) -> Result<(), String>;
}

#[async_trait]
impl<F, Fut> Handler for F
where
    F: Fn(Job) -> Fut + Send + Sync,
    Fut: std::future::Future<Output = Result<(), String>> + Send,
{
    async fn run(&self, job: &Job) -> Result<(), String> {
        (self)(job.clone()).await
    }
}

/// Runs registered handlers for claimed jobs.
#[derive(Clone)]
pub struct Worker {
    db: PgPool,
    handlers: Arc<HashMap<String, Arc<dyn Handler>>>,
    lease: Duration,
    retry: Duration,
}

pub struct WorkerBuilder {
    db: PgPool,
    handlers: HashMap<String, Arc<dyn Handler>>,
    lease: Duration,
    retry: Duration,
}

impl Worker {
    pub fn builder(db: PgPool) -> WorkerBuilder {
        WorkerBuilder {
            db,
            handlers: HashMap::new(),
            lease: DEFAULT_LEASE,
            retry: DEFAULT_RETRY,
        }
    }

    /// Claim and run one job. Returns `false` when nothing was due.
    pub async fn run_once(&self) -> sqlx::Result<bool> {
        let Some(job) = claim(&self.db, self.lease).await? else {
            return Ok(false);
        };
        self.execute(job).await?;
        Ok(true)
    }

    async fn execute(&self, job: Job) -> sqlx::Result<()> {
        let result = match self.handlers.get(&job.kind) {
            Some(h) => h.run(&job).await,
            None => Err(format!("no handler for job kind {}", job.kind)),
        };
        match result {
            Ok(()) => complete(&self.db, job.id).await,
            Err(e) => {
                tracing::warn!(job = %job.id, kind = %job.kind, attempt = job.attempts, "job failed: {e}");
                fail_with(&self.db, &job, &e, self.retry).await
            }
        }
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
                    match claim(&self.db, self.lease).await {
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
    pub fn handler(mut self, kind: impl Into<String>, handler: impl Handler + 'static) -> Self {
        self.handlers.insert(kind.into(), Arc::new(handler));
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
            lease: self.lease,
            retry: self.retry,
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
