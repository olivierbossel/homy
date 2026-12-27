//! Errors the app sends, and problems members report: whose they are, who reads them, what is kept.
use crate::common;
use common::*;
use homy_core::logs::issues;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn get(app: &axum::Router, token: &str, uri: &str) -> Value {
    let r = send(app, "GET", uri, Some(token), None).await;
    assert_eq!(r.status, 200, "{uri}: {:?}", r.json);
    r.json
}

async fn post(app: &axum::Router, token: &str, uri: &str, body: Value) -> TestResponse {
    send(app, "POST", uri, Some(token), Some(body)).await
}

/// The installation's admin, and the owner of another household.
async fn two(app: &axum::Router) -> (String, String) {
    let admin = owner(app).await;
    let r = register(app, "olga@example.com", None).await;
    (admin, r.json["token"].as_str().unwrap().to_string())
}

fn crash() -> Value {
    json!({"version": "0.1.0", "platform": "ios", "errors": [{
        "kind": "crash", "name": "TypeError",
        "message": "Unexpected token in \"Ana's gifts\" from ana@example.com",
        "stack": ["at f (/assets/index-a1.js:1:2)"],
        "screen": "/shopping", "app": "shopping", "times": 3, "ago": 5}]})
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn errors_of_the_app_become_issues(db: PgPool) {
    let (app, s) = test_app_with_logs(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let (admin, olga) = two(&app).await;
    let mut sent = crash();
    // Neither the household nor the member is the app's to say.
    let theirs = get(&app, &admin, "/api/me").await["current_household_id"].clone();
    sent["errors"][0]["household_id"] = theirs.clone();
    sent["household_id"] = theirs;
    let r = post(&app, &olga, "/api/logs/app", sent).await;
    assert_eq!(r.status, 204, "{:?}", r.json);
    // An address instead of a pattern is dropped.
    let mut elsewhere = crash();
    elsewhere["errors"][0]["screen"] = json!("https://homy.example/s/secret?x=1");
    post(&app, &olga, "/api/logs/app", elsewhere).await;
    s.logs.flush().await;

    let seen = get(&app, &olga, "/api/logs?source=app").await;
    let e = seen["entries"].as_array().unwrap();
    assert_eq!(e.len(), 2, "{seen}");
    assert_eq!(e[0]["route"], Value::Null);
    let e = &e[1];
    assert_eq!(
        (&e["event"], &e["level"], &e["code"], &e["app"], &e["route"]),
        (
            &json!("app.crash"),
            &json!("error"),
            &json!("TypeError"),
            &json!("shopping"),
            &json!("/shopping")
        )
    );
    assert_eq!(
        e["message"], "Unexpected token in \"…\" from [email]",
        "nothing of the household"
    );
    assert_eq!(e["details"]["stack"][0], "at f (/assets/index-a1.js:1:2)");
    let me = get(&app, &olga, "/api/me").await;
    assert_eq!(e["user_id"], me["user"]["id"]);
    assert_eq!(e["household_id"], me["current_household_id"]);
    assert!(!seen.to_string().contains("secret"), "{seen}");
    let mine = get(&app, &admin, "/api/logs?source=app").await;
    assert_eq!(mine["entries"], json!([]));
    let all = get(&app, &admin, "/api/instance/issues").await;
    assert_eq!(all[0]["event"], "app.crash", "{all}");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_app_can_only_send_so_much(db: PgPool) {
    let (app, _) = test_app_with_logs(db, &[]);
    let admin = owner(&app).await;
    let uri = "/api/logs/app";
    let many = |n: usize| {
        let mut c = crash();
        let one = c["errors"][0].clone();
        c["errors"] = json!(vec![one; n]);
        c
    };
    assert_eq!(post(&app, &admin, uri, many(21)).await.status, 400);
    let mut no_version = crash();
    no_version["version"] = json!("<b>");
    assert_eq!(post(&app, &admin, uri, no_version).await.status, 400);
    let mut huge = crash();
    huge["errors"][0]["message"] = json!("x".repeat(70_000));
    assert_eq!(post(&app, &admin, uri, huge).await.status, 413);
    for _ in 0..3 {
        assert_eq!(post(&app, &admin, uri, many(20)).await.status, 204);
    }
    let r = post(&app, &admin, uri, many(1)).await;
    assert_eq!(
        (r.status, &r.json["error"]["code"]),
        (429, &json!("too_many"))
    );
    assert_eq!(
        send(&app, "POST", uri, None, Some(crash())).await.status,
        401
    );
    let r = post(&app, &admin, "/api/tokens", json!({"name": "agent"})).await;
    let token = r.json["secret"].as_str().unwrap().to_string();
    assert_eq!(post(&app, &token, uri, crash()).await.status, 403);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn reports_reach_those_who_may_read_them(db: PgPool) {
    let (app, s) = test_app_with_logs(db.clone(), &[("HOMY_ALLOW_SIGNUP", "true")]);
    let (admin, olga) = two(&app).await;
    let made = post(
        &app,
        &olga,
        "/api/shopping/lists",
        json!({"name": "Gifts", "space": "mine"}),
    )
    .await;
    assert_eq!(made.status, 201, "{:?}", made.json);
    s.logs.flush().await;
    let trace: uuid::Uuid = sqlx::query_scalar(
        "SELECT trace_id FROM log_events WHERE route = 'POST /api/shopping/lists'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let words = "My list of gifts vanished";
    let body = json!({"text": format!("  {words} "), "screen": "/shopping", "version": "0.1.0",
        "platform": "web", "traces": [trace]});
    let r = post(&app, &olga, "/api/logs/reports", body.clone()).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let id = r.json["id"].as_str().unwrap().to_string();

    let theirs = get(&app, &olga, "/api/logs/reports").await;
    assert_eq!(theirs[0]["text"], words);
    let d = get(&app, &olga, &format!("/api/logs/reports/{id}")).await;
    assert_eq!(d["entries"][0]["route"], "POST /api/shopping/lists", "{d}");
    // Another household's owner sees none, unless they run the installation.
    assert_eq!(get(&app, &admin, "/api/logs/reports").await, json!([]));
    let r = send(
        &app,
        "GET",
        &format!("/api/logs/reports/{id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    let all = get(&app, &admin, "/api/instance/reports?handled=false").await;
    assert_eq!(all[0]["id"], json!(id));
    let one = format!("/api/instance/reports/{id}");
    let done = json!({"handled": true});
    for (method, uri) in [
        ("GET", "/api/instance/reports"),
        ("GET", one.as_str()),
        ("PATCH", one.as_str()),
    ] {
        let r = send(&app, method, uri, Some(&olga), Some(done.clone())).await;
        assert_eq!(r.status, 403, "{method} {uri}");
    }

    // The words are never in the logs, nor in what admins are told.
    s.logs.flush().await;
    let logged: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM log_events WHERE message || details::text ILIKE '%vanished%'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(logged, 0);
    let smtp = common::fake_smtp::start().await;
    let env = smtp.env().map(|(k, v)| (k.to_string(), v.to_string()));
    let mailer = homy_core::mail::Mailer::from_env(|k| {
        env.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone())
    })
    .unwrap()
    .unwrap();
    let alert = || issues::alert(&db, &s.config.channels, Some(&mailer), None);
    assert_eq!(alert().await.unwrap(), 1);
    assert_eq!(alert().await.unwrap(), 0);
    let mails = smtp.messages();
    assert_eq!(mails.len(), 1);
    assert!(mails[0].data.contains("reported a problem"));
    assert!(!mails[0].data.contains("vanished"));

    let fresh = "/api/instance/issues/fresh";
    assert_eq!(get(&app, &admin, fresh).await["count"], 1);
    let r = send(&app, "PATCH", &one, Some(&admin), Some(done)).await;
    assert_eq!(r.status, 204);
    assert_eq!(get(&app, &admin, fresh).await["count"], 0);
    assert_eq!(
        get(&app, &admin, "/api/instance/reports?handled=false").await,
        json!([])
    );

    for bad in [
        json!({"text": " ", "version": "0.1.0"}),
        json!({"text": "x".repeat(4_001), "version": "0.1.0"}),
        json!({"text": "x", "version": ""}),
    ] {
        let r = post(&app, &olga, "/api/logs/reports", bad).await;
        assert_eq!(r.status, 400);
    }
    for _ in 0..9 {
        let r = post(&app, &olga, "/api/logs/reports", body.clone()).await;
        assert_eq!(r.status, 201);
    }
    assert_eq!(
        post(&app, &olga, "/api/logs/reports", body).await.status,
        429
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn agents_go_from_a_report_to_its_cause(db: PgPool) {
    let (app, s) = test_app_with_logs(db, &[]);
    let admin = owner(&app).await;
    post(&app, &admin, "/api/logs/app", crash()).await;
    s.logs.flush().await;
    let body = json!({"text": "É".repeat(4_000), "screen": "/shopping", "version": "0.1.0"});
    let id = post(&app, &admin, "/api/logs/reports", body).await.json["id"].clone();
    let r = post(
        &app,
        &admin,
        "/api/tokens",
        json!({"name": "agent", "can_logs": true}),
    )
    .await;
    let token = r.json["secret"].as_str().unwrap().to_string();
    let call = |args: Value| {
        let (app, token) = (app.clone(), token.clone());
        async move {
            let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": "logs_reports", "arguments": args}});
            let r = post(&app, &token, "/mcp", body).await.json;
            let text = r["result"]["content"][0]["text"].as_str().unwrap();
            assert!(text.len() <= 12_000);
            serde_json::from_str::<Value>(text).unwrap()
        }
    };
    let list = call(json!({})).await;
    assert_eq!(list["reports"][0]["id"], id, "{list}");
    assert_eq!(
        call(json!({"status": "handled"})).await["reports"],
        json!([])
    );
    let one = call(json!({"report": id, "scope": "installation"})).await;
    // The open problem of the same screen.
    assert_eq!(one["issues"][0]["event"], "app.crash", "{one}");
    // An API token isn't the app: it can't report in a member's name.
    let r = post(
        &app,
        &token,
        "/api/logs/reports",
        json!({"text": "x", "version": "1"}),
    )
    .await;
    assert_eq!(r.status, 403);
}
