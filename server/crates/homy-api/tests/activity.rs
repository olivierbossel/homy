//! Settings → Activity: the owner sees, retries, dismisses and pauses the household's jobs.

mod common;
use axum::Router;
use common::*;
use homy_api::state::AppState;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn household_id(app: &Router, token: &str) -> Uuid {
    let r = send(app, "GET", "/api/me", Some(token), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["current_household_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap()
}

async fn member(app: &Router, owner: &str, email: &str) -> String {
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(owner),
        Some(json!({"role": "member"})),
    )
    .await;
    let r = register(app, email, inv.json["code"].as_str()).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["token"].as_str().unwrap().to_string()
}

/// A photo analysis job that fails at once: its payload has no photo.
async fn failing_job(state: &AppState, household: Uuid) -> Uuid {
    homy_jobs::enqueue(
        &state.db,
        homy_jobs::NewJob::new("photo.analyze", json!({}))
            .household(household)
            .max_attempts(1),
    )
    .await
    .unwrap()
}

async fn jobs(app: &Router, token: &str, list: &str) -> Vec<Value> {
    let r = send(
        app,
        "GET",
        &format!("/api/activity/jobs?list={list}"),
        Some(token),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json.as_array().unwrap().clone()
}

async fn badge(app: &Router, token: &str) -> i64 {
    let r = send(app, "GET", "/api/activity/badge", Some(token), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["failed"].as_i64().unwrap()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_owner_sees_retries_and_dismisses_failures(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let ana = member(&app, &owner, "ana@example.com").await;
    let hid = household_id(&app, &owner).await;
    let id = failing_job(&state, hid).await;
    drain(&state, 5).await;

    let r = send(&app, "GET", "/api/activity", Some(&owner), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert!(r.json["paused_at"].is_null());
    let kind = r.json["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["kind"] == "photo.analyze")
        .unwrap()
        .clone();
    assert_eq!(
        (kind["failed"].as_i64(), kind["app"].as_str()),
        (Some(1), Some("photos"))
    );
    let failed = jobs(&app, &owner, "failed").await;
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["id"], id.to_string());
    assert!(
        failed[0]["last_error"]
            .as_str()
            .unwrap()
            .contains("photo_id")
    );
    assert_eq!(badge(&app, &owner).await, 1);

    // Members don't see the household's jobs.
    assert_eq!(badge(&app, &ana).await, 0);
    for uri in ["/api/activity", "/api/activity/jobs"] {
        assert_eq!(send(&app, "GET", uri, Some(&ana), None).await.status, 403);
    }
    let retry = format!("/api/activity/jobs/{id}/retry");
    assert_eq!(
        send(&app, "POST", &retry, Some(&ana), None).await.status,
        403
    );

    // Retry runs it again from the first attempt.
    assert_eq!(
        send(&app, "POST", &retry, Some(&owner), None).await.status,
        204
    );
    let now = jobs(&app, &owner, "now").await;
    assert_eq!((now.len(), now[0]["attempts"].as_i64()), (1, Some(0)));
    assert_eq!(badge(&app, &owner).await, 0);
    drain(&state, 5).await;
    assert_eq!(badge(&app, &owner).await, 1);
    // Only failed jobs can be retried.
    let r = send(
        &app,
        "POST",
        "/api/activity/jobs/{x}/retry"
            .replace("{x}", &Uuid::now_v7().to_string())
            .as_str(),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.status, 404);

    // Dismissed, it leaves the failures and the badge, and stays in the history.
    let r = send(
        &app,
        "POST",
        &format!("/api/activity/jobs/{id}/dismiss"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!((r.status, r.json["dismissed"].as_i64()), (200, Some(1)));
    assert!(jobs(&app, &owner, "failed").await.is_empty());
    assert_eq!(badge(&app, &owner).await, 0);
    assert!(
        jobs(&app, &owner, "history")
            .await
            .iter()
            .any(|j| j["id"] == id.to_string())
    );

    // Dismiss all.
    failing_job(&state, hid).await;
    failing_job(&state, hid).await;
    drain(&state, 5).await;
    let r = send(
        &app,
        "POST",
        "/api/activity/jobs/dismiss-failed",
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.json["dismissed"].as_i64(), Some(2));
    assert_eq!(badge(&app, &owner).await, 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn paused_jobs_wait_until_resumed(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let hid = household_id(&app, &owner).await;
    let r = send(
        &app,
        "PUT",
        "/api/activity/pause",
        Some(&owner),
        Some(json!({"paused": true})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert!(r.json["paused_at"].is_string());

    homy_jobs::enqueue(
        &state.db,
        homy_jobs::NewJob::new("photos.analyze", json!({})).household(hid),
    )
    .await
    .unwrap();
    assert_eq!(drain(&state, 5).await, 0, "a paused household's job ran");
    let now = jobs(&app, &owner, "now").await;
    assert_eq!((now.len(), now[0]["status"].as_str()), (1, Some("queued")));

    let r = send(
        &app,
        "PUT",
        "/api/activity/pause",
        Some(&owner),
        Some(json!({"paused": false})),
    )
    .await;
    assert!(r.json["paused_at"].is_null());
    assert_eq!(drain(&state, 5).await, 1);
    assert!(jobs(&app, &owner, "now").await.is_empty());
    let history = jobs(&app, &owner, "history").await;
    assert_eq!(history[0]["status"], "done");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn other_households_and_apps_that_are_off_are_hidden(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let owner = owner(&app).await;
    let hid = household_id(&app, &owner).await;
    let other = register(&app, "other@example.com", None).await;
    let other = other.json["token"].as_str().unwrap().to_string();
    failing_job(&state, hid).await;
    drain(&state, 5).await;

    assert_eq!(badge(&app, &other).await, 0);
    assert!(jobs(&app, &other, "history").await.is_empty());
    let r = send(&app, "GET", "/api/activity", Some(&other), None).await;
    assert!(r.json["kinds"].as_array().unwrap().is_empty());
    let id = jobs(&app, &owner, "failed").await[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let r = send(
        &app,
        "POST",
        &format!("/api/activity/jobs/{id}/dismiss"),
        Some(&other),
        None,
    )
    .await;
    assert_eq!(r.status, 404);

    // Photos off: its jobs disappear from the page and the badge.
    let apps: Vec<&str> = [
        "invoices",
        "subscriptions",
        "budget",
        "accounts",
        "documents",
        "calendar",
        "contacts",
        "shopping",
        "chores",
    ]
    .to_vec();
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&owner),
        Some(json!({ "enabled": apps })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(badge(&app, &owner).await, 0);
    assert!(jobs(&app, &owner, "failed").await.is_empty());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn old_finished_jobs_are_forgotten(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let hid = household_id(&app, &owner).await;
    for (status, age_days, dismissed) in [
        ("done", 8, false),
        ("done", 1, false),
        ("failed", 40, true),
        ("failed", 40, false),
    ] {
        sqlx::query(
            "INSERT INTO jobs (id, household_id, kind, status, updated_at, dismissed_at)
             VALUES ($1, $2, 'photo.analyze', $3, now() - make_interval(days => $4),
                     CASE WHEN $5 THEN now() - make_interval(days => $4) END)",
        )
        .bind(Uuid::now_v7())
        .bind(hid)
        .bind(status)
        .bind(age_days)
        .bind(dismissed)
        .execute(&state.db)
        .await
        .unwrap();
    }
    assert_eq!(homy_core::activity::cleanup(&state.db).await.unwrap(), 2);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs")
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(left, 2);
}
