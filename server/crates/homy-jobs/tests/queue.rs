use homy_jobs::{
    Handler, Job, NewJob, OnStopped, Outcome, Worker, blocking, claim, current, enqueue, killed,
    recover,
};
use serde_json::json;
use sqlx::PgPool;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

async fn add(db: &PgPool, job: NewJob) -> uuid::Uuid {
    enqueue(db, job).await.unwrap().unwrap()
}

async fn status(db: &PgPool, id: uuid::Uuid) -> (String, i32, Option<String>) {
    sqlx::query_as("SELECT status, attempts, last_error FROM jobs WHERE id = $1")
        .bind(id)
        .fetch_one(db)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn job_succeeds(db: PgPool) {
    let seen = Arc::new(AtomicUsize::new(0));
    let s = seen.clone();
    let worker = Worker::builder(db.clone())
        .handler("ping", move |job: Job| {
            let s = s.clone();
            async move {
                assert_eq!(job.payload["n"], 1);
                s.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        })
        .build();
    let id = enqueue(&db, NewJob::new("ping", json!({"n": 1})))
        .await
        .unwrap()
        .unwrap();
    assert!(worker.run_once().await.unwrap());
    assert!(!worker.run_once().await.unwrap());
    assert_eq!(seen.load(Ordering::SeqCst), 1);
    assert_eq!(status(&db, id).await.0, "done");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn job_fails_retries_then_gives_up(db: PgPool) {
    let worker = Worker::builder(db.clone())
        .handler("boom", |_job: Job| async {
            Err::<(), _>("nope".to_string())
        })
        .build();
    let id = enqueue(&db, NewJob::new("boom", json!({})).max_attempts(2))
        .await
        .unwrap()
        .unwrap();

    assert!(worker.run_once().await.unwrap());
    let (s, attempts, err) = status(&db, id).await;
    assert_eq!(
        (s.as_str(), attempts, err.as_deref()),
        ("queued", 1, Some("nope"))
    );
    // Backed off: not due yet.
    assert!(!worker.run_once().await.unwrap());

    sqlx::query("UPDATE jobs SET run_at = now() WHERE id = $1")
        .bind(id)
        .execute(&db)
        .await
        .unwrap();
    assert!(worker.run_once().await.unwrap());
    assert_eq!(status(&db, id).await.0, "failed");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn unknown_kind_fails(db: PgPool) {
    let worker = Worker::builder(db.clone()).build();
    let id = enqueue(&db, NewJob::new("mystery", json!({})).max_attempts(1))
        .await
        .unwrap()
        .unwrap();
    worker.run_once().await.unwrap();
    let (s, _, err) = status(&db, id).await;
    assert_eq!(s, "failed");
    assert!(err.unwrap().contains("no handler"));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn concurrent_claims_are_exclusive(db: PgPool) {
    for i in 0..10 {
        enqueue(&db, NewJob::new("x", json!({"i": i})))
            .await
            .unwrap();
    }
    let mut tasks = Vec::new();
    for _ in 0..8 {
        let db = db.clone();
        tasks.push(tokio::spawn(async move {
            let mut ids = Vec::new();
            while let Some(job) = claim(&db, Duration::from_secs(600)).await.unwrap() {
                ids.push(job.id);
            }
            ids
        }));
    }
    let mut all = Vec::new();
    for t in tasks {
        all.extend(t.await.unwrap());
    }
    let total = all.len();
    all.sort();
    all.dedup();
    assert_eq!(total, 10);
    assert_eq!(all.len(), 10);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn stale_lease_is_reclaimed(db: PgPool) {
    let id = add(&db, NewJob::new("x", json!({}))).await;
    let lease = Duration::from_secs(600);
    assert!(claim(&db, lease).await.unwrap().is_some());
    assert!(claim(&db, lease).await.unwrap().is_none());
    sqlx::query("UPDATE jobs SET locked_at = now() - interval '11 minutes' WHERE id = $1")
        .bind(id)
        .execute(&db)
        .await
        .unwrap();
    let again = claim(&db, lease).await.unwrap().unwrap();
    assert_eq!(again.id, id);
    assert_eq!(again.attempts, 2);
}

const BEAT: Duration = Duration::from_millis(30);

async fn household(db: &PgPool) -> uuid::Uuid {
    let id = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO households (id, name) VALUES ($1, 'Test')")
        .bind(id)
        .execute(db)
        .await
        .unwrap();
    id
}

async fn ask(db: &PgPool, id: uuid::Uuid, stop: &str) {
    let r = sqlx::query("UPDATE jobs SET stop_requested = $2 WHERE id = $1 AND status = 'running'")
        .bind(id)
        .bind(stop)
        .execute(db)
        .await
        .unwrap();
    assert_eq!(r.rows_affected(), 1);
}

async fn until(what: &str, mut ok: impl AsyncFnMut() -> bool) {
    for _ in 0..500 {
        if ok().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("never happened: {what}");
}

#[derive(Clone, Default)]
struct Hook(Arc<AtomicUsize>);

#[async_trait::async_trait]
impl OnStopped for Hook {
    async fn stopped(&self, _job: &Job) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_long_job_keeps_its_lock(db: PgPool) {
    let lease = Duration::from_millis(300);
    let worker = Worker::builder(db.clone())
        .lease(lease)
        .heartbeat(BEAT)
        .handler("long", |_job: Job| async {
            tokio::time::sleep(Duration::from_millis(900)).await;
            Ok(())
        })
        .build();
    let id = add(&db, NewJob::new("long", json!({}))).await;
    let run = tokio::spawn(async move { worker.run_once().await.unwrap() });
    until("running", async || status(&db, id).await.0 == "running").await;
    while !run.is_finished() {
        assert!(claim(&db, lease).await.unwrap().is_none(), "taken over");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let (s, attempts, _) = status(&db, id).await;
    assert_eq!((s.as_str(), attempts), ("done", 1));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_running_job_is_stopped_with_its_programs(db: PgPool) {
    let hook = Hook::default();
    let ended = Arc::new(AtomicUsize::new(0));
    let e = ended.clone();
    let worker = Worker::builder(db.clone())
        .heartbeat(BEAT)
        .on_stopped(hook.clone())
        .handler("forever", move |_job: Job| {
            let e = e.clone();
            async move {
                blocking(move || {
                    while !killed() {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    e.fetch_add(1, Ordering::SeqCst);
                })
                .await
                .map_err(|e| e.to_string())
            }
        })
        .build();
    let id = add(&db, NewJob::new("forever", json!({}))).await;
    let run = tokio::spawn(async move { worker.run_once().await.unwrap() });
    until("running", async || status(&db, id).await.0 == "running").await;
    ask(&db, id, "cancel").await;
    assert!(run.await.unwrap());
    assert_eq!(status(&db, id).await.0, "cancelled");
    assert_eq!(hook.0.load(Ordering::SeqCst), 1);
    until("program ended", async || ended.load(Ordering::SeqCst) == 1).await;
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_job_asked_to_stop_whose_worker_died_is_stopped(db: PgPool) {
    let hook = Hook::default();
    let worker = Worker::builder(db.clone()).on_stopped(hook.clone()).build();
    let id = add(&db, NewJob::new("x", json!({}))).await;
    claim(&db, Duration::from_secs(60)).await.unwrap().unwrap();
    ask(&db, id, "cancel").await;
    assert!(!worker.run_once().await.unwrap());
    assert_eq!(
        status(&db, id).await.0,
        "running",
        "its worker may be alive"
    );
    sqlx::query("UPDATE jobs SET locked_at = now() - interval '2 minutes'")
        .execute(&db)
        .await
        .unwrap();
    assert!(!worker.run_once().await.unwrap());
    assert_eq!(status(&db, id).await.0, "cancelled");
    assert_eq!(hook.0.load(Ordering::SeqCst), 1);
}

/// Counts to `n` items, `per` a turn, pausing between items when asked to.
fn counter(n: i64, per: i64, each: Duration, seen: Arc<AtomicUsize>) -> impl homy_jobs::Handler {
    move |job: Job| {
        let seen = seen.clone();
        async move {
            let ctx = current();
            let from = job.payload["at"].as_i64().unwrap_or(0);
            ctx.left(n - from);
            for i in from..(from + per).min(n) {
                if ctx.should_stop() {
                    return Ok(Outcome::Again(json!({ "at": i })));
                }
                tokio::time::sleep(each).await;
                seen.fetch_add(1, Ordering::SeqCst);
                ctx.step(1);
            }
            Ok::<_, String>(if from + per < n {
                Outcome::Again(json!({ "at": from + per }))
            } else {
                Outcome::Done
            })
        }
    }
}

async fn progress(db: &PgPool) -> (i64, Option<i64>, String, bool) {
    sqlx::query_as("SELECT progress_done, progress_total, status, paused_at IS NOT NULL FROM jobs")
        .fetch_one(db)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn turns_are_one_job_that_keeps_its_progress(db: PgPool) {
    let seen = Arc::new(AtomicUsize::new(0));
    let worker = Worker::builder(db.clone())
        .handler("count", counter(5, 2, Duration::ZERO, seen.clone()))
        .build();
    add(&db, NewJob::new("count", json!({}))).await;
    assert!(worker.run_once().await.unwrap());
    // `fetch_one` on the whole table would hide a second row: there is one.
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(rows, 1);
    assert_eq!(progress(&db).await, (2, Some(5), "queued".into(), false));
    while worker.run_once().await.unwrap() {}
    assert_eq!(progress(&db).await, (5, Some(5), "done".into(), false));
    assert_eq!(seen.load(Ordering::SeqCst), 5);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_paused_job_goes_on_where_it_was(db: PgPool) {
    let seen = Arc::new(AtomicUsize::new(0));
    let worker = Worker::builder(db.clone())
        .heartbeat(BEAT)
        .handler("count", {
            let seen = seen.clone();
            move |job: Job| {
                let seen = seen.clone();
                async move {
                    // The first turn waits for the pause after three items, however late it comes.
                    let first = job.payload["at"].is_null();
                    let per = if first { 3 } else { 12 };
                    let out = counter(12, per, Duration::ZERO, seen).run(&job).await;
                    if first {
                        until("asked to stop", async || current().should_stop()).await;
                    }
                    out
                }
            }
        })
        .build();
    let id = add(&db, NewJob::new("count", json!({}))).await;
    let w = worker.clone();
    let run = tokio::spawn(async move { w.run_once().await.unwrap() });
    until("some progress", async || progress(&db).await.0 >= 2).await;
    ask(&db, id, "pause").await;
    run.await.unwrap();
    let (done, total, s, paused) = progress(&db).await;
    assert!(done < 12, "it ran to its end");
    assert_eq!((total, s.as_str(), paused), (Some(12), "queued", true));
    assert!(!worker.run_once().await.unwrap(), "a paused job ran");

    sqlx::query("UPDATE jobs SET paused_at = NULL")
        .execute(&db)
        .await
        .unwrap();
    assert!(worker.run_once().await.unwrap());
    assert_eq!(progress(&db).await, (12, Some(12), "done".into(), false));
    assert_eq!(seen.load(Ordering::SeqCst), 12, "an item was done twice");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_paused_kind_holds_running_and_waiting_jobs(db: PgPool) {
    let hid = household(&db).await;
    let seen = Arc::new(AtomicUsize::new(0));
    let worker = Worker::builder(db.clone())
        .heartbeat(BEAT)
        .handler(
            "count",
            counter(50, 50, Duration::from_millis(40), seen.clone()),
        )
        .handler("other", |_job: Job| async { Ok(()) })
        .build();
    add(&db, NewJob::new("count", json!({})).household(hid)).await;
    let w = worker.clone();
    let run = tokio::spawn(async move { w.run_once().await.unwrap() });
    until("some progress", async || progress(&db).await.0 >= 2).await;
    sqlx::query(
        "INSERT INTO job_kind_settings (household_id, kind, paused_at) VALUES ($1, 'count', now())",
    )
    .bind(hid)
    .execute(&db)
    .await
    .unwrap();
    run.await.unwrap();
    assert_eq!(progress(&db).await.2, "queued");
    add(&db, NewJob::new("other", json!({})).household(hid)).await;
    // Only the other kind runs.
    assert!(worker.run_once().await.unwrap());
    assert!(!worker.run_once().await.unwrap());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_kind_turned_off_queues_only_what_a_member_asks_for(db: PgPool) {
    let hid = household(&db).await;
    sqlx::query(
        "INSERT INTO job_kind_settings (household_id, kind, disabled_at) VALUES ($1, 'x', now())",
    )
    .bind(hid)
    .execute(&db)
    .await
    .unwrap();
    let job = || NewJob::new("x", json!({})).household(hid);
    assert!(enqueue(&db, job()).await.unwrap().is_none());
    assert!(enqueue(&db, job().requested()).await.unwrap().is_some());
    let other = household(&db).await;
    let job = NewJob::new("x", json!({})).household(other);
    assert!(enqueue(&db, job).await.unwrap().is_some());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_worker_that_lost_its_job_changes_nothing(db: PgPool) {
    let worker = Worker::builder(db.clone())
        .heartbeat(BEAT)
        .handler("slow", |_job: Job| async {
            tokio::time::sleep(Duration::from_secs(20)).await;
            Ok(())
        })
        .build();
    let id = add(&db, NewJob::new("slow", json!({}))).await;
    let run = tokio::spawn(async move { worker.run_once().await.unwrap() });
    until("running", async || status(&db, id).await.0 == "running").await;
    sqlx::query("UPDATE jobs SET claim_id = gen_random_uuid() WHERE id = $1")
        .bind(id)
        .execute(&db)
        .await
        .unwrap();
    // It gives up long before its 20 seconds.
    tokio::time::timeout(Duration::from_secs(5), run)
        .await
        .expect("still running")
        .unwrap();
    assert_eq!(status(&db, id).await.0, "running");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_job_that_crashes_fails(db: PgPool) {
    let worker = Worker::builder(db.clone())
        .handler("panic", |job: Job| async move {
            assert!(job.payload["fine"].is_boolean(), "boom");
            Ok(())
        })
        .build();
    let id = add(&db, NewJob::new("panic", json!({})).max_attempts(1)).await;
    assert!(worker.run_once().await.unwrap());
    let (s, _, err) = status(&db, id).await;
    assert_eq!(s, "failed");
    assert!(err.unwrap().contains("crashed"));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn interrupted_jobs_go_on_when_the_server_starts(db: PgPool) {
    let lease = Duration::from_secs(60);
    let mut ids = Vec::new();
    // Interrupted, asked to pause, asked to stop, on its last attempt.
    for (ask, max) in [
        (None, 5),
        (Some("pause"), 5),
        (Some("cancel"), 5),
        (None, 1),
    ] {
        let id = add(&db, NewJob::new("long", json!({})).max_attempts(max)).await;
        assert_eq!(claim(&db, lease).await.unwrap().unwrap().id, id);
        sqlx::query("UPDATE jobs SET stop_requested = $2, progress_done = 7 WHERE id = $1")
            .bind(id)
            .bind(ask)
            .execute(&db)
            .await
            .unwrap();
        ids.push(id);
    }
    assert_eq!(recover(&db).await.unwrap(), 2);
    let mut seen = Vec::new();
    for id in ids {
        let row: (String, bool, i64) = sqlx::query_as(
            "SELECT status, paused_at IS NOT NULL, progress_done FROM jobs WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&db)
        .await
        .unwrap();
        seen.push(row);
    }
    let row = |status: &str, paused| (status.to_string(), paused, 7);
    assert_eq!(
        seen,
        [
            row("queued", false),
            row("queued", true),
            row("running", false),
            row("running", false)
        ]
    );
}
