use homy_jobs::{Job, NewJob, Worker, claim, enqueue};
use serde_json::json;
use sqlx::PgPool;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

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
        .unwrap();
    assert!(worker.run_once().await.unwrap());
    assert!(!worker.run_once().await.unwrap());
    assert_eq!(seen.load(Ordering::SeqCst), 1);
    assert_eq!(status(&db, id).await.0, "done");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn job_fails_retries_then_gives_up(db: PgPool) {
    let worker = Worker::builder(db.clone())
        .handler("boom", |_job: Job| async { Err("nope".to_string()) })
        .build();
    let id = enqueue(&db, NewJob::new("boom", json!({})).max_attempts(2))
        .await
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
    let id = enqueue(&db, NewJob::new("x", json!({}))).await.unwrap();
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
