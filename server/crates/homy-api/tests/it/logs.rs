use crate::common;
use common::*;
use homy_logs::{Entry, Level};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn instance_logs(app: &axum::Router, token: &str, query: &str) -> Vec<Value> {
    let r = send(
        app,
        "GET",
        &format!("/api/instance/logs?{query}"),
        Some(token),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["entries"].as_array().unwrap().clone()
}

async fn household_logs(app: &axum::Router, token: &str, query: &str) -> Vec<Value> {
    let r = send(app, "GET", &format!("/api/logs?{query}"), Some(token), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["entries"].as_array().unwrap().clone()
}

async fn join(app: &axum::Router, owner: &str, email: &str, role: &str) -> String {
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(owner),
        Some(json!({ "role": role })),
    )
    .await;
    let r = register(app, email, inv.json["code"].as_str()).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["token"].as_str().unwrap().to_string()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn api_tokens_do_not_read_logs(db: PgPool) {
    let (app, _s) = test_app_with_logs(db, &[]);
    // An owner who is also the installation's admin.
    let owner = owner(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/tokens",
        Some(&owner),
        Some(json!({"name": "script"})),
    )
    .await;
    let token = r.json["secret"].as_str().unwrap().to_string();
    let trace = uuid::Uuid::now_v7();
    for uri in ["/api/logs", "/api/instance/logs"] {
        for uri in [uri.to_string(), format!("{uri}/traces/{trace}")] {
            let r = send(&app, "GET", &uri, Some(&owner), None).await;
            assert_eq!(r.status, 200, "{uri}");
            let r = send(&app, "GET", &uri, Some(&token), None).await;
            assert_eq!(r.status, 403, "{uri}");
        }
    }
}

async fn new_list(app: &axum::Router, token: &str, name: &str, space: &str) -> TestResponse {
    let r = send(
        app,
        "POST",
        "/api/shopping/lists",
        Some(token),
        Some(json!({ "name": name, "space": space })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn changes_and_failures_are_kept_reads_are_not(db: PgPool) {
    let (app, s) = test_app_with_logs(db, &[]);
    let owner = owner(&app).await;
    new_list(&app, &owner, "Secret surprise party", "family").await;
    send(&app, "GET", "/api/shopping/lists", Some(&owner), None).await;
    let missing = uuid::Uuid::now_v7();
    let r = send(
        &app,
        "DELETE",
        &format!("/api/shopping/lists/{missing}"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    s.logs.flush().await;

    let made = instance_logs(
        &app,
        &owner,
        "event=request&route=POST%20/api/shopping/lists",
    )
    .await;
    assert_eq!(made.len(), 1, "{made:?}");
    let e = &made[0];
    assert_eq!(e["app"], "shopping");
    assert_eq!(e["status"], 201);
    assert_eq!(e["user_name"], "owner");
    assert_eq!(e["household_name"], "Test home");
    assert_eq!(e["space_kind"], "family");
    assert_eq!(e["level"], "info");

    let failed = instance_logs(&app, &owner, "code=not_found&app=shopping").await;
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["event"], "request.failed");
    assert_eq!(failed[0]["item_id"], missing.to_string());

    assert!(instance_logs(&app, &owner, "route=GET").await.is_empty());
    // What the member wrote is nowhere.
    let all = instance_logs(&app, &owner, "limit=200").await;
    let text = serde_json::to_string(&all).unwrap();
    assert!(!text.contains("surprise"), "{text}");
    assert!(!text.contains("owner@example.com"), "{text}");
    assert!(!text.contains(&owner), "{text}");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_trace_goes_from_the_request_to_its_job(db: PgPool) {
    let (app, s) = test_app_with_logs(db, &[]);
    let owner = owner(&app).await;
    let png = {
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(8, 8)
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    };
    let mut body = b"--x\r\nContent-Disposition: form-data; name=\"file\"; filename=\"salary-letter.png\"\r\nContent-Type: image/png\r\n\r\n".to_vec();
    body.extend(png);
    body.extend(b"\r\n--x--\r\n");
    let req = axum::http::Request::post("/api/inbox")
        .header("authorization", format!("Bearer {owner}"))
        .header("content-type", "multipart/form-data; boundary=x")
        .body(axum::body::Body::from(body))
        .unwrap();
    let res = tower::ServiceExt::oneshot(app.clone(), req).await.unwrap();
    assert_eq!(res.status(), 201);
    let trace = res.headers()["x-trace-id"].to_str().unwrap().to_string();
    drain(&s, 5).await;
    s.logs.flush().await;

    let r = send(
        &app,
        "GET",
        &format!("/api/instance/logs/traces/{trace}"),
        Some(&owner),
        None,
    )
    .await;
    let entries = r.json.as_array().unwrap();
    let events: Vec<&str> = entries
        .iter()
        .map(|e| e["event"].as_str().unwrap())
        .collect();
    assert_eq!(events[0], "request", "{events:?}");
    assert!(events.contains(&"job.started"), "{events:?}");
    let job = entries
        .iter()
        .find(|e| e["event"] == "job.started")
        .unwrap();
    assert_eq!(job["source"], "job");
    assert_eq!(job["user_name"], "owner");
    assert!(job["job_id"].is_string());
    assert!(!r.json.to_string().contains("salary"), "{}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn owners_read_their_household_without_private_spaces(db: PgPool) {
    let (app, s) = test_app_with_logs(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let admin = owner(&app).await;
    let r = register(&app, "olga@example.com", None).await;
    let olga = r.json["token"].as_str().unwrap().to_string();
    let ana = join(&app, &olga, "ana@example.com", "admin").await;
    let sam = join(&app, &olga, "sam@example.com", "member").await;

    new_list(&app, &admin, "elsewhere", "family").await;
    new_list(&app, &ana, "private", "mine").await;
    new_list(&app, &ana, "shared", "family").await;
    // A failure of Ana's whose space nobody knows.
    let gone = uuid::Uuid::now_v7();
    send(
        &app,
        "DELETE",
        &format!("/api/shopping/lists/{gone}"),
        Some(&ana),
        None,
    )
    .await;
    s.logs.flush().await;

    // Neither an admin of the household nor a member reads them; an owner isn't an installation admin.
    for t in [&ana, &sam] {
        assert_eq!(
            send(&app, "GET", "/api/logs", Some(t), None).await.status,
            403
        );
    }
    assert_eq!(
        send(&app, "GET", "/api/instance/logs", Some(&olga), None)
            .await
            .status,
        403
    );

    let lists = household_logs(&app, &olga, "route=POST%20/api/shopping/lists").await;
    assert_eq!(lists.len(), 1, "{lists:?}");
    assert_eq!(lists[0]["space_kind"], "family");
    assert_eq!(lists[0]["limited"], false);

    let failed = household_logs(&app, &olga, "code=not_found").await;
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert_eq!(failed[0]["limited"], true);
    assert_eq!(failed[0]["message"], Value::Null);
    assert_eq!(failed[0]["item_id"], Value::Null);
    assert_eq!(failed[0]["status"], 404);
    // Its words aren't found either.
    assert!(
        household_logs(&app, &olga, "code=not_found&text=DELETE")
            .await
            .is_empty()
    );
    // Asking for another household changes nothing.
    let me = send(&app, "GET", "/api/me", Some(&admin), None).await;
    let other = me.json["current_household_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        household_logs(&app, &olga, &format!("household={other}"))
            .await
            .is_empty()
    );
    // Nor does the trace of someone's private change.
    let private = instance_logs(&app, &admin, "route=POST%20/api/shopping/lists").await;
    let private = private
        .iter()
        .find(|e| e["space_kind"] == "personal")
        .unwrap();
    let uri = format!("/api/logs/traces/{}", private["trace_id"].as_str().unwrap());
    let r = send(&app, "GET", &uri, Some(&olga), None).await;
    assert!(!r.json.to_string().contains("personal"), "{}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn pages_follow_each_other(db: PgPool) {
    let (app, s) = test_app_with_logs(db, &[]);
    let owner = owner(&app).await;
    homy_logs::new_trace(&s.logs, async {
        for n in 0..25 {
            Entry::new(Level::Warn, "test.page", format!("entry {n}")).record();
        }
    })
    .await;
    s.logs.flush().await;
    let (mut seen, mut cursor) = (Vec::new(), String::new());
    loop {
        let uri = format!("/api/instance/logs?event=test.&limit=10&cursor={cursor}");
        let r = send(&app, "GET", &uri, Some(&owner), None).await;
        seen.extend(
            r.json["entries"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["message"].as_str().unwrap().to_string()),
        );
        match r.json["next"].as_str() {
            Some(c) => cursor = c.into(),
            None => break,
        }
    }
    let want: Vec<String> = (0..25).rev().map(|n| format!("entry {n}")).collect();
    assert_eq!(seen, want);
    for bad in ["level=loud", "cursor=nope"] {
        let r = send(
            &app,
            "GET",
            &format!("/api/instance/logs?{bad}"),
            Some(&owner),
            None,
        )
        .await;
        assert_eq!(r.status, 400, "{bad}");
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn tracing_lines_panics_and_calls_are_kept(db: PgPool) {
    let (app, s) = test_app_with_logs(db, &[]);
    let owner = owner(&app).await;
    homy_logs::new_trace(&s.logs, async {
        tracing::warn!(target: "homy_core::test", count = 3, "could not reach https://user:pw@example.com/a?key=1");
        tracing::warn!(target: "some_library", "a library's warning");
        tracing::info!(target: "some_library", "a library's chatter");
        let _ = homy_logs::outbound("telegram", "send", async { Err::<(), _>("timed out") }).await;
        let _ = homy_logs::spawn(async { panic!("boom") }).await;
    })
    .await;
    s.logs.flush().await;
    let all = instance_logs(&app, &owner, "level=warn").await;
    let find = |event: &str| {
        all.iter()
            .find(|e| e["event"] == event)
            .unwrap_or_else(|| panic!("no {event} in {all:?}"))
    };
    let line = find("homy_core.test");
    assert_eq!(line["message"], "could not reach https://example.com/…");
    assert_eq!(line["details"]["count"], 3);
    find("some_library");
    assert!(instance_logs(&app, &owner, "text=chatter").await.is_empty());
    let call = find("service.failed");
    assert_eq!(call["details"]["service"], "telegram");
    let panic = find("panic");
    assert_eq!(panic["message"], "boom");
    assert!(panic["details"]["at"].as_str().unwrap().contains("logs.rs"));
    assert_eq!(panic["trace_id"], call["trace_id"]);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn admins_choose_how_long_and_how_much(db: PgPool) {
    let (app, s) = test_app_with_logs(db.clone(), &[]);
    let owner = owner(&app).await;
    let patch = |body: Value| {
        let (app, owner) = (app.clone(), owner.clone());
        async move {
            send(
                &app,
                "PATCH",
                "/api/instance/settings",
                Some(&owner),
                Some(body),
            )
            .await
        }
    };
    let r = send(&app, "GET", "/api/instance/settings", Some(&owner), None).await;
    assert_eq!(r.json["log_retention_days"], 30);
    assert_eq!(r.json["log_max_mb"], 1024);
    assert_eq!(r.json["log_detail_until"], Value::Null);
    for bad in [
        json!({"log_retention_days": 0}),
        json!({"log_retention_days": 400}),
        json!({"log_max_mb": 1}),
        json!({"log_detail_hours": 25}),
    ] {
        assert_eq!(patch(bad).await.status, 400);
    }
    let r = patch(json!({"log_retention_days": 7, "log_detail_hours": 2})).await;
    assert_eq!(r.json["log_retention_days"], 7);
    assert!(r.json["log_detail_until"].is_string());
    // Reads count from now on.
    send(&app, "GET", "/api/shopping/lists", Some(&owner), None).await;
    s.logs.flush().await;
    assert_eq!(
        instance_logs(&app, &owner, "route=GET%20/api/shopping/lists")
            .await
            .len(),
        1
    );
    let r = patch(json!({"log_detail_hours": 0})).await;
    assert_eq!(r.json["log_detail_until"], Value::Null);
    send(&app, "GET", "/api/shopping/lists", Some(&owner), None).await;
    s.logs.flush().await;
    assert_eq!(
        instance_logs(&app, &owner, "route=GET%20/api/shopping/lists")
            .await
            .len(),
        1
    );

    // Days past the retention go; so do the oldest when there is too much.
    let days = || async {
        sqlx::query_scalar::<_, String>(
            "SELECT inhrelid::regclass::text FROM pg_inherits WHERE inhparent = 'log_events'::regclass ORDER BY 1",
        )
        .fetch_all(&db)
        .await
        .unwrap()
    };
    let today = chrono::Utc::now().date_naive();
    for back in [40u64, 5] {
        let d = today - chrono::Days::new(back);
        sqlx::query(&format!(
            "CREATE TABLE log_events_{} PARTITION OF log_events FOR VALUES FROM ('{d} 00:00+00') TO ('{} 00:00+00')",
            d.format("%Y%m%d"),
            d + chrono::Days::new(1)
        ))
        .execute(&db)
        .await
        .unwrap();
    }
    assert_eq!(days().await.len(), 6);
    assert!(!homy_logs::keep_within(&db, 7, 1 << 30).await.unwrap());
    assert_eq!(days().await.len(), 5);
    assert!(
        homy_logs::keep_within(&db, 7, 1).await.unwrap(),
        "today alone is too much"
    );
    let left = days().await;
    assert_eq!(left[0], format!("log_events_{}", today.format("%Y%m%d")));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_deleted_household_takes_its_logs(db: PgPool) {
    let (app, s) = test_app_with_logs(db.clone(), &[("HOMY_ALLOW_SIGNUP", "true")]);
    let admin = owner(&app).await;
    let r = register(&app, "olga@example.com", None).await;
    let olga = r.json["token"].as_str().unwrap().to_string();
    let me = send(&app, "GET", "/api/me", Some(&olga), None).await;
    let hid = me.json["current_household_id"]
        .as_str()
        .unwrap()
        .to_string();
    new_list(&app, &olga, "x", "family").await;
    s.logs.flush().await;
    assert!(
        !instance_logs(&app, &admin, &format!("household={hid}"))
            .await
            .is_empty()
    );
    let r = send(
        &app,
        "DELETE",
        &format!("/api/instance/households/{hid}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    s.logs.flush().await;
    assert!(
        instance_logs(&app, &admin, &format!("household={hid}"))
            .await
            .is_empty()
    );
}
