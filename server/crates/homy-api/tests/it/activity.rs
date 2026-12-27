//! The household's jobs: members follow them, the owner and admins control them.

use crate::common;
use axum::{Router, body::Body, http::Request};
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

fn group(activity: &Value, id: &str) -> Value {
    let groups = activity["groups"].as_array().unwrap();
    groups.iter().find(|g| g["id"] == id).unwrap().clone()
}

/// Send a file to the Inbox.
async fn scan(app: &Router, token: &str, name: &str) -> Value {
    let b = "homyboundary";
    let body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/pdf\r\n\r\n%PDF-1.4 x\r\n--{b}--\r\n"
    );
    let req = Request::post("/api/inbox")
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    assert_eq!(status, 201, "{}", String::from_utf8_lossy(&bytes));
    serde_json::from_slice(&bytes).unwrap()
}

async fn post(app: &Router, token: &str, uri: &str) -> u16 {
    send(app, "POST", uri, Some(token), None).await.status
}

async fn set_group(app: &Router, token: &str, id: &str, body: Value) -> TestResponse {
    let uri = format!("/api/activity/groups/{id}");
    send(app, "PUT", &uri, Some(token), Some(body)).await
}

async fn queue(state: &AppState, household: Uuid, kind: &str, payload: Value) -> Option<Uuid> {
    let job = homy_jobs::NewJob::new(kind, payload).household(household);
    homy_jobs::enqueue(&state.db, job).await.unwrap()
}

async fn status(state: &AppState, id: Uuid) -> (String, Option<String>) {
    sqlx::query_as("SELECT status, stop_requested FROM jobs WHERE id = $1")
        .bind(id)
        .fetch_one(&state.db)
        .await
        .unwrap()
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
    let kind = group(&r.json, "photo_analysis");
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

    // Members see the household's jobs, not the failures.
    assert_eq!(badge(&app, &ana).await, 0);
    let r = send(&app, "GET", "/api/activity", Some(&ana), None).await;
    assert_eq!(group(&r.json, "photo_analysis")["failed"], 0);
    assert!(jobs(&app, &ana, "history").await.is_empty());
    let r = send(
        &app,
        "GET",
        "/api/activity/jobs?list=failed",
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.status, 403);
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
    assert_eq!(group(&r.json, "photo_analysis")["failed"], 0);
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
        "money",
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

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_worker_runs_every_kind(db: PgPool) {
    use std::collections::BTreeSet;
    let (_app, state) = test_app_with_state(db, &[]);
    let known: BTreeSet<&str> = homy_core::activity::GROUPS
        .iter()
        .flat_map(|g| g.kinds.iter().map(|k| k.kind))
        .collect();
    let worker = homy_api::worker::worker(&state);
    assert_eq!(worker.kinds().collect::<BTreeSet<_>>(), known);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_job_is_paused_resumed_and_stopped(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let owner = owner(&app).await;
    let ana = member(&app, &owner, "ana@example.com").await;
    let hid = household_id(&app, &owner).await;
    let id = queue(&state, hid, "photos.analyze", json!({}))
        .await
        .unwrap();
    let uri = |what: &str| format!("/api/activity/jobs/{id}/{what}");

    // Members and other households can't.
    let other = register(&app, "other@example.com", None).await;
    let other = other.json["token"].as_str().unwrap().to_string();
    for what in ["pause", "resume", "cancel"] {
        assert_eq!(post(&app, &ana, &uri(what)).await, 403, "{what}");
        assert_eq!(post(&app, &other, &uri(what)).await, 404, "{what}");
    }

    assert_eq!(post(&app, &owner, &uri("pause")).await, 204);
    assert_eq!(drain(&state, 5).await, 0, "a paused job ran");
    let waiting = jobs(&app, &ana, "waiting").await;
    assert!(waiting[0]["paused_at"].is_string());
    assert_eq!(
        (&waiting[0]["can_pause"], &waiting[0]["can_stop"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(post(&app, &owner, &uri("resume")).await, 204);
    assert_eq!(drain(&state, 5).await, 1);
    assert_eq!(post(&app, &owner, &uri("cancel")).await, 409, "it is over");

    let id = queue(&state, hid, "photos.analyze", json!({}))
        .await
        .unwrap();
    let uri = |what: &str| format!("/api/activity/jobs/{id}/{what}");
    assert_eq!(post(&app, &owner, &uri("cancel")).await, 204);
    assert_eq!(status(&state, id).await.0, "cancelled");
    assert_eq!(
        badge(&app, &owner).await,
        0,
        "a stopped job isn't a failure"
    );
    assert_eq!(jobs(&app, &ana, "history").await[0]["status"], "cancelled");
    // It can run again.
    assert_eq!(post(&app, &owner, &uri("retry")).await, 204);
    assert_eq!(status(&state, id).await.0, "queued");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_running_job_stops_when_that_is_safe(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let hid = household_id(&app, &owner).await;
    // (kind, pause, stop) while it runs.
    for (kind, pause, stop) in [
        ("photos.analyze", 204, 204),
        ("photo.analyze", 409, 204),
        ("portable.import", 409, 409),
        ("calendar.invite", 409, 409),
        ("storage.place", 409, 409),
    ] {
        let id = queue(&state, hid, kind, json!({})).await.unwrap();
        sqlx::query("UPDATE jobs SET status = 'running', locked_at = now() WHERE id = $1")
            .bind(id)
            .execute(&state.db)
            .await
            .unwrap();
        let running = jobs(&app, &owner, "running").await;
        let j = running.iter().find(|j| j["id"] == id.to_string()).unwrap();
        assert_eq!(j["can_pause"], json!(pause == 204), "{kind}");
        assert_eq!(j["can_stop"], json!(stop == 204), "{kind}");
        let uri = |what: &str| format!("/api/activity/jobs/{id}/{what}");
        assert_eq!(post(&app, &owner, &uri("pause")).await, pause, "{kind}");
        assert_eq!(post(&app, &owner, &uri("cancel")).await, stop, "{kind}");
        let asked = (stop == 204).then(|| "cancel".to_string());
        assert_eq!(
            status(&state, id).await,
            ("running".into(), asked),
            "{kind}"
        );
    }
    // Moving files isn't stopped, even while it waits.
    let id = queue(&state, hid, "storage.place", json!({}))
        .await
        .unwrap();
    let uri = format!("/api/activity/jobs/{id}/cancel");
    assert_eq!(post(&app, &owner, &uri).await, 409);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn stopping_a_scan_leaves_it_ready_to_be_read_again(db: PgPool) {
    let (app, _state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let sent = scan(&app, &owner, "bill.pdf").await;
    let item = format!("/api/inbox/{}", sent["id"].as_str().unwrap());
    let job = jobs(&app, &owner, "waiting").await[0].clone();
    assert_eq!(job["label"], "bill.pdf");
    let uri = |what: &str| format!("/api/activity/jobs/{}/{what}", job["id"].as_str().unwrap());
    assert_eq!(post(&app, &owner, &uri("cancel")).await, 204);
    let r = send(&app, "GET", &item, Some(&owner), None).await;
    assert_eq!(
        (&r.json["status"], &r.json["error"]),
        (&json!("failed"), &json!("Stopped"))
    );
    assert_eq!(post(&app, &owner, &uri("retry")).await, 204);
    let r = send(&app, "GET", &item, Some(&owner), None).await;
    assert_eq!(r.json["status"], "processing");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_kind_of_work_is_paused_and_turned_off(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let ana = member(&app, &owner, "ana@example.com").await;
    let hid = household_id(&app, &owner).await;
    let body = json!({"paused": true});
    assert_eq!(
        set_group(&app, &ana, "photo_analysis", body.clone())
            .await
            .status,
        403
    );
    assert_eq!(
        set_group(&app, &owner, "nothing", body.clone())
            .await
            .status,
        404
    );

    let r = set_group(&app, &owner, "photo_analysis", body).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert!(group(&r.json, "photo_analysis")["paused_at"].is_string());
    let waiting = queue(&state, hid, "photos.analyze", json!({}))
        .await
        .unwrap();
    assert_eq!(drain(&state, 5).await, 0);

    // Off: what waits is stopped, and nothing new is queued.
    let r = set_group(&app, &owner, "photo_analysis", json!({"enabled": false})).await;
    let g = group(&r.json, "photo_analysis");
    assert!(g["disabled_at"].is_string() && g["paused_at"].is_string());
    assert_eq!(status(&state, waiting).await.0, "cancelled");
    assert!(
        queue(&state, hid, "photo.analyze", json!({}))
            .await
            .is_none()
    );

    // On again: it catches up with the library, once.
    let on = json!({"enabled": true, "paused": false});
    let r = set_group(&app, &owner, "photo_analysis", on.clone()).await;
    let g = group(&r.json, "photo_analysis");
    assert!(g["disabled_at"].is_null() && g["paused_at"].is_null());
    assert_eq!(g["queued"], 1);
    let r = set_group(&app, &owner, "photo_analysis", on).await;
    assert_eq!(group(&r.json, "photo_analysis")["queued"], 1);

    // Homy can't do without reading scans.
    let r = set_group(&app, &owner, "scans", json!({"enabled": false})).await;
    assert_eq!(r.status, 400);
    assert_eq!(
        set_group(&app, &owner, "scans", json!({"paused": true}))
            .await
            .status,
        200
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn estimates_come_from_what_was_done(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let hid = household_id(&app, &owner).await;
    let waiting = async |n: usize| {
        for _ in 0..n {
            queue(&state, hid, "photo.thumbnail", json!({}))
                .await
                .unwrap();
        }
        let r = send(&app, "GET", "/api/activity", Some(&owner), None).await;
        group(&r.json, "photo_thumbnails")["eta_seconds"].clone()
    };
    let done = async |n: usize| {
        for _ in 0..n {
            sqlx::query(
                "INSERT INTO jobs (id, household_id, kind, status, active_ms, finished_at)
                 VALUES ($1, $2, 'photo.thumbnail', 'done', 2000, now())",
            )
            .bind(Uuid::now_v7())
            .bind(hid)
            .execute(&state.db)
            .await
            .unwrap();
        }
    };
    done(2).await;
    assert!(waiting(20).await.is_null(), "two jobs say nothing");
    done(1).await;
    // 20 jobs of 2 s, four at a time.
    assert_eq!(waiting(0).await, 10);

    // A library run goes by its own pace: 1 s a photo, 60 left.
    sqlx::query(
        "INSERT INTO jobs (id, household_id, kind, status, locked_at, started_at, active_ms,
                           progress_done, progress_total)
         VALUES ($1, $2, 'photos.analyze', 'running', now(), now(), 40000, 40, 100)",
    )
    .bind(Uuid::now_v7())
    .bind(hid)
    .execute(&state.db)
    .await
    .unwrap();
    assert_eq!(jobs(&app, &owner, "running").await[0]["eta_seconds"], 60);
    let r = send(&app, "GET", "/api/activity/badge", Some(&owner), None).await;
    assert_eq!(
        r.json["job"],
        json!({"kind": "photos.analyze", "percent": 40, "eta_seconds": 60})
    );
    assert_eq!(
        (&r.json["running"], &r.json["waiting"]),
        (&json!(1), &json!(20))
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn private_items_stay_unnamed(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let ana = member(&app, &owner, "ana@example.com").await;
    scan(&app, &ana, "secret.pdf").await;
    let mine = jobs(&app, &ana, "waiting").await;
    assert_eq!(
        (&mine[0]["label"], &mine[0]["private"]),
        (&json!("secret.pdf"), &json!(false))
    );
    let theirs = jobs(&app, &owner, "waiting").await;
    assert_eq!(
        (&theirs[0]["label"], &theirs[0]["private"]),
        (&json!(null), &json!(true))
    );
    // Work on the whole library isn't about a private item.
    let hid = household_id(&app, &owner).await;
    queue(&state, hid, "photos.analyze", json!({}))
        .await
        .unwrap();
    let all = jobs(&app, &owner, "waiting").await;
    let library = all.iter().find(|j| j["kind"] == "photos.analyze").unwrap();
    assert_eq!(library["private"], false);
}
