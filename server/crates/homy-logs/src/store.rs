//! Writes entries in batches, and forgets old days.

use crate::{Entry, Level, VERSION, issues, quietly};
use chrono::{DateTime, Days, NaiveDate, Utc};
use sqlx::{FromRow, PgPool, Postgres, QueryBuilder};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

/// Entries waiting to be written, at most: past that, new ones are dropped and counted.
const WAITING: usize = 10_000;
const BATCH: usize = 500;
/// How long an entry may wait for others to be written with it.
const LINGER: Duration = Duration::from_millis(800);
/// How often settings are read again, days made and sizes checked.
const UPKEEP: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct Settings {
    #[sqlx(rename = "log_retention_days")]
    pub retention_days: i32,
    #[sqlx(rename = "log_max_mb")]
    pub max_mb: i32,
    #[sqlx(rename = "log_detail_until")]
    pub detail_until: Option<DateTime<Utc>>,
    #[sqlx(rename = "log_detail_household")]
    pub detail_household: Option<Uuid>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            retention_days: 30,
            max_mb: 1024,
            detail_until: None,
            detail_household: None,
        }
    }
}

pub async fn settings(db: &PgPool) -> sqlx::Result<Settings> {
    sqlx::query_as(
        "SELECT log_retention_days, log_max_mb, log_detail_until, log_detail_household
         FROM instance_settings",
    )
    .fetch_one(db)
    .await
}

enum Msg {
    Entry(Box<Entry>),
    Flush(oneshot::Sender<()>),
}

#[derive(Debug)]
struct Shared {
    tx: mpsc::Sender<Msg>,
    rx: Mutex<Option<mpsc::Receiver<Msg>>>,
    dropped: AtomicU64,
    settings: RwLock<Settings>,
    /// Today alone fills the space allowed: only problems are kept.
    full: AtomicBool,
}

/// Where entries go. Cheap to clone. Entries wait until [`Logs::start`] gives it a database.
#[derive(Debug, Clone)]
pub struct Logs(Option<Arc<Shared>>);

impl Default for Logs {
    fn default() -> Self {
        Self::new()
    }
}

impl Logs {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel(WAITING);
        Self(Some(Arc::new(Shared {
            tx,
            rx: Mutex::new(Some(rx)),
            dropped: AtomicU64::new(0),
            settings: RwLock::new(Settings::default()),
            full: AtomicBool::new(false),
        })))
    }

    /// Keeps nothing.
    pub fn off() -> Self {
        Self(None)
    }

    /// Use these settings from now on, without waiting for the next upkeep.
    pub fn apply(&self, s: Settings) {
        if let Some(l) = &self.0 {
            *l.settings.write().unwrap_or_else(|e| e.into_inner()) = s;
        }
    }

    /// Whether everything is kept for `household` now.
    pub fn detailed(&self, household: Option<Uuid>) -> bool {
        self.0.as_ref().is_some_and(|l| {
            let s = l.settings.read().unwrap_or_else(|e| e.into_inner());
            s.detail_until.is_some_and(|t| t > Utc::now())
                && s.detail_household.is_none_or(|h| Some(h) == household)
        })
    }

    pub(crate) fn push(&self, e: Entry) {
        let Some(l) = &self.0 else { return };
        if (e.level == Level::Debug && !self.detailed(e.ctx.household_id))
            || (e.level < Level::Warn && l.full.load(Ordering::Relaxed))
        {
            return;
        }
        if l.tx.try_send(Msg::Entry(Box::new(e))).is_err() {
            l.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Wait until what was recorded so far is written (at most a few seconds).
    pub async fn flush(&self) {
        let Some(l) = &self.0 else { return };
        let (tx, rx) = oneshot::channel();
        let written = async {
            if l.tx.send(Msg::Flush(tx)).await.is_ok() {
                let _ = rx.await;
            }
        };
        let _ = tokio::time::timeout(Duration::from_secs(5), written).await;
    }

    /// Write to `db` from now on, in the background. Once: later calls do nothing.
    pub fn start(&self, db: PgPool) -> tokio::task::JoinHandle<()> {
        let Some(l) = self.0.clone() else {
            return tokio::spawn(async {});
        };
        let rx = l.rx.lock().unwrap_or_else(|e| e.into_inner()).take();
        tokio::spawn(quietly(async move {
            if let Some(rx) = rx {
                run(&l, rx, &db).await;
            }
        }))
    }
}

async fn run(l: &Shared, mut rx: mpsc::Receiver<Msg>, db: &PgPool) {
    upkeep(l, db).await;
    let mut tick = tokio::time::interval(UPKEEP);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    tick.tick().await;
    let mut batch: Vec<Entry> = Vec::new();
    loop {
        let mut told = Vec::new();
        tokio::select! {
            m = rx.recv() => match m {
                Some(Msg::Entry(e)) => batch.push(*e),
                Some(Msg::Flush(t)) => told.push(t),
                None => return,
            },
            _ = tick.tick() => {
                upkeep(l, db).await;
                continue;
            }
        }
        let until = tokio::time::Instant::now() + LINGER;
        while told.is_empty() && batch.len() < BATCH {
            match tokio::time::timeout_at(until, rx.recv()).await {
                Ok(Some(Msg::Entry(e))) => batch.push(*e),
                Ok(Some(Msg::Flush(t))) => told.push(t),
                Ok(None) | Err(_) => break,
            }
        }
        let dropped = l.dropped.swap(0, Ordering::Relaxed);
        if dropped > 0 {
            batch.push(
                Entry::new(
                    Level::Warn,
                    "logs.dropped",
                    format!("{dropped} log entries were lost: too many at once"),
                )
                .code("logs_dropped")
                .with("count", dropped),
            );
        }
        write(db, &mut batch).await;
        for t in told {
            let _ = t.send(());
        }
    }
}

/// Write the batch, waiting for a database that is away. Entries meanwhile wait in the queue.
async fn write(db: &PgPool, batch: &mut Vec<Entry>) {
    let mut wait = Duration::from_secs(1);
    let mut tries = 0;
    while !batch.is_empty() {
        let Err(e) = insert(db, batch).await else {
            batch.clear();
            return;
        };
        if db.is_closed() {
            return;
        }
        tries += 1;
        // A day without its partition (the clock jumped) is made here.
        let _ = ensure_days(db).await;
        if matches!(e, sqlx::Error::Database(_)) && tries >= 3 {
            // The database answers and refuses: these entries would be refused forever.
            tracing::error!("{} log entries can't be kept: {e}", batch.len());
            batch.clear();
            return;
        }
        if tries == 1 {
            tracing::warn!("cannot write logs, trying again: {e}");
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(Duration::from_secs(30));
    }
}

async fn insert(db: &PgPool, batch: &[Entry]) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    let issues = issues::group(&mut tx, batch).await?;
    let mut q = QueryBuilder::<Postgres>::new(
        "INSERT INTO log_events (id, at, level, source, event, message, code, trace_id,
             household_id, space_id, user_id, token_id, app, route, status, duration_ms, job_id,
             item_id, version, details, issue_id) ",
    );
    q.push_values(batch.iter().zip(issues), |mut r, (e, issue)| {
        let c = &e.ctx;
        r.push_bind(e.id)
            .push_bind(e.at)
            .push_bind(e.level as i16)
            .push_bind(c.source.unwrap_or("server"))
            .push_bind(&e.event)
            .push_bind(&e.message)
            .push_bind(&e.code)
            .push_bind(c.trace_id)
            .push_bind(c.household_id)
            .push_bind(c.space_id)
            .push_bind(c.user_id)
            .push_bind(c.token_id)
            .push_bind(c.app)
            .push_bind(&c.route)
            .push_bind(e.status)
            .push_bind(e.duration_ms)
            .push_bind(c.job_id)
            .push_bind(c.item_id)
            .push_bind(e.version.as_deref().unwrap_or(VERSION))
            .push_bind(serde_json::Value::Object(e.details.clone()))
            .push_bind(issue);
    });
    q.build().execute(&mut *tx).await?;
    tx.commit().await
}

/// Issues, and what members report, are kept this long after they were last seen, or as long as the logs if that is longer.
const ISSUE_DAYS: i32 = 90;

async fn upkeep(l: &Shared, db: &PgPool) {
    let done = async {
        ensure_days(db).await?;
        let s = settings(db).await?;
        *l.settings.write().unwrap_or_else(|e| e.into_inner()) = s.clone();
        let full = keep_within(db, s.retention_days, i64::from(s.max_mb) * 1024 * 1024).await?;
        l.full.store(full, Ordering::Relaxed);
        for old in [
            "DELETE FROM log_issues WHERE last_seen < now() - make_interval(days => $1)",
            "DELETE FROM problem_reports WHERE at < now() - make_interval(days => $1)",
        ] {
            sqlx::query(old)
                .bind(s.retention_days.max(ISSUE_DAYS))
                .execute(db)
                .await?;
        }
        Ok::<_, sqlx::Error>(())
    };
    if let Err(e) = done.await
        && !db.is_closed()
    {
        tracing::warn!("log upkeep: {e}");
    }
}

fn name(day: NaiveDate) -> String {
    format!("log_events_{}", day.format("%Y%m%d"))
}

/// Make the partitions of yesterday to the day after tomorrow.
pub async fn ensure_days(db: &PgPool) -> sqlx::Result<()> {
    let today = Utc::now().date_naive();
    let days: Vec<NaiveDate> = [today - Days::new(1)]
        .into_iter()
        .chain((0..3).map(|n| today + Days::new(n)))
        .collect();
    let have = partitions(db).await?;
    for day in days {
        if have.iter().any(|p| p.day == day) {
            continue;
        }
        let made = sqlx::query(&format!(
            "CREATE TABLE IF NOT EXISTS {} PARTITION OF log_events
             FOR VALUES FROM ('{day} 00:00+00') TO ('{} 00:00+00')",
            name(day),
            day + Days::new(1)
        ))
        .execute(db)
        .await;
        // Another server of the installation may make it at the same moment.
        if let Err(e) = made
            && !partitions(db).await?.iter().any(|p| p.day == day)
        {
            return Err(e);
        }
    }
    Ok(())
}

struct Partition {
    day: NaiveDate,
    bytes: i64,
}

/// The days kept, oldest first.
async fn partitions(db: &PgPool) -> sqlx::Result<Vec<Partition>> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT c.relname::text, pg_total_relation_size(c.oid)
         FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid
         WHERE i.inhparent = 'log_events'::regclass ORDER BY c.relname",
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(n, bytes)| {
            let day = NaiveDate::parse_from_str(n.strip_prefix("log_events_")?, "%Y%m%d").ok()?;
            Some(Partition { day, bytes })
        })
        .collect())
}

/// Forget the days older than `days`, then the oldest until the logs take at most `max_bytes`.
/// Today is never forgotten; returns whether it alone takes more.
pub async fn keep_within(db: &PgPool, days: i32, max_bytes: i64) -> sqlx::Result<bool> {
    let today = Utc::now().date_naive();
    let oldest = today - Days::new(days.max(1) as u64);
    let mut kept = partitions(db).await?;
    let mut total: i64 = kept.iter().map(|p| p.bytes).sum();
    while let Some(p) = kept.first() {
        if p.day >= today || (p.day >= oldest && total <= max_bytes) {
            break;
        }
        sqlx::query(&format!("DROP TABLE IF EXISTS {}", name(p.day)))
            .execute(db)
            .await?;
        total -= p.bytes;
        kept.remove(0);
    }
    Ok(total > max_bytes)
}

/// Forget everything about a household that is deleted.
pub async fn forget_household<'e>(
    db: impl sqlx::PgExecutor<'e>,
    household: Uuid,
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM log_events WHERE household_id = $1")
        .bind(household)
        .execute(db)
        .await?;
    Ok(())
}
