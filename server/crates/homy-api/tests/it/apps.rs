use crate::common;

use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

const ALL: [&str; 9] = [
    "money",
    "documents",
    "calendar",
    "contacts",
    "shopping",
    "photos",
    "chores",
    "todo",
    "rewards",
];

fn all_but(off: &[&str]) -> Value {
    json!(ALL.iter().filter(|a| !off.contains(a)).collect::<Vec<_>>())
}

async fn set_apps(app: &Router, token: &str, enabled: Value) -> TestResponse {
    send(
        app,
        "PUT",
        "/api/households/current/apps",
        Some(token),
        Some(json!({ "enabled": enabled })),
    )
    .await
}

async fn member(app: &Router, owner: &str, email: &str, role: &str) -> String {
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
async fn owner_chooses_apps_and_disabled_apps_are_hidden_but_kept(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;

    // A new household starts with every app on and the picker still to show.
    let me = send(&app, "GET", "/api/me", Some(&t), None).await;
    let h = &me.json["households"][0];
    assert_eq!(h["apps"], json!(ALL));
    assert_eq!(h["apps_setup_done"], false);

    let catalog = send(&app, "GET", "/api/apps/catalog", Some(&t), None).await;
    assert_eq!(catalog.json.as_array().unwrap().len(), 9);
    assert!(
        catalog
            .json
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a["requires"] == json!([]))
    );

    // Some data in Shopping.
    let r = send(
        &app,
        "POST",
        "/api/shopping/lists",
        Some(&t),
        Some(json!({ "name": "Hardware", "space": "family" })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);

    // Only the owner chooses; the ids of the apps merged into Money are unknown.
    let admin = member(&app, &t, "admin@example.com", "admin").await;
    let kid = member(&app, &t, "kid@example.com", "member").await;
    assert_eq!(
        set_apps(&app, &admin, all_but(&["shopping"])).await.status,
        403
    );
    assert_eq!(
        set_apps(&app, &kid, all_but(&["shopping"])).await.status,
        403
    );
    let r = set_apps(&app, &t, json!(["documents", "accounts"])).await;
    assert!(r.status == 400 || r.status == 422, "{}", r.status);
    let r = set_apps(&app, &t, json!(["documents", "nope"])).await;
    assert!(r.status == 400 || r.status == 422, "{}", r.status);

    let r = set_apps(&app, &t, all_but(&["shopping"])).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["apps"], all_but(&["shopping"]));
    assert_eq!(r.json["apps_setup_done"], true);

    // Turned off: 404 for every member, other apps unaffected.
    for tok in [&t, &kid] {
        let r = send(&app, "GET", "/api/shopping/lists", Some(tok), None).await;
        assert_eq!(r.status, 404, "{:?}", r.json);
    }
    let r = send(&app, "GET", "/api/invoices", Some(&kid), None).await;
    assert_eq!(r.status, 200);
    let me = send(&app, "GET", "/api/me", Some(&kid), None).await;
    assert_eq!(me.json["households"][0]["apps"], all_but(&["shopping"]));

    // Back on: the data is still there.
    assert_eq!(set_apps(&app, &t, json!(ALL)).await.status, 200);
    let r = send(&app, "GET", "/api/shopping/lists", Some(&kid), None).await;
    assert_eq!(r.status, 200);
    assert!(
        r.json
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["name"] == "Hardware")
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn assistant_tools_and_calendar_follow_apps(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let tok = send(
        &app,
        "POST",
        "/api/tokens",
        Some(&t),
        Some(json!({ "name": "agent" })),
    )
    .await;
    let agent = tok.json["secret"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        "/api/invoices",
        Some(&t),
        Some(json!({ "payee": "Swisscom", "amount_minor": 8990, "due_date": "2026-12-31" })),
    )
    .await;
    assert_eq!(r.status, 201);

    let names = |r: &TestResponse| -> Vec<String> {
        r.json["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect()
    };
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let r = send(&app, "POST", "/mcp", Some(&agent), Some(list.clone())).await;
    assert!(names(&r).contains(&"list_bills".to_string()));

    let range = "/api/events?from=2026-12-01&to=2027-01-31&tz=Europe/Zurich";
    let kinds = |r: &TestResponse| -> Vec<String> {
        r.json
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["kind"].as_str().unwrap().to_string())
            .collect()
    };
    let r = send(&app, "GET", range, Some(&t), None).await;
    assert!(kinds(&r).contains(&"invoice".to_string()));

    // Money off: no bill tools, no bill due dates on the calendar.
    assert_eq!(set_apps(&app, &t, all_but(&["money"])).await.status, 200);
    let r = send(&app, "POST", "/mcp", Some(&agent), Some(list)).await;
    let tools = names(&r);
    assert!(!tools.iter().any(|n| n.contains("bill")), "{tools:?}");
    assert!(tools.contains(&"overview".to_string()));
    assert!(tools.contains(&"add_event".to_string()));
    let r = send(
        &app,
        "POST",
        "/mcp",
        Some(&agent),
        Some(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
                    "params": {"name": "list_bills", "arguments": {}}})),
    )
    .await;
    assert!(r.json["error"].is_object(), "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/mcp",
        Some(&agent),
        Some(json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                    "params": {"name": "overview", "arguments": {}}})),
    )
    .await;
    let text = r.json["result"]["content"][0]["text"].as_str().unwrap();
    let overview: Value = serde_json::from_str(text).unwrap();
    assert!(overview.get("bills").is_none(), "{overview}");
    assert!(overview.get("next_7_days").is_some(), "{overview}");

    let r = send(&app, "GET", range, Some(&t), None).await;
    assert_eq!(r.status, 200);
    assert!(!kinds(&r).contains(&"invoice".to_string()));

    // Calendar off: its private feed goes away too.
    let feed = send(&app, "POST", "/api/calendar/feed", Some(&t), None).await;
    let path = format!(
        "/api/calendar/feed.ics?token={}",
        feed.json["token"].as_str().unwrap()
    );
    let get_feed = || Request::get(&path).body(Body::empty()).unwrap();
    assert_eq!(send_raw(&app, get_feed()).await.0, 200);
    assert_eq!(
        set_apps(&app, &t, all_but(&["money", "calendar"]))
            .await
            .status,
        200
    );
    assert_eq!(send_raw(&app, get_feed()).await.0, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn inbox_files_only_into_apps_that_are_on(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[("HOMY_AI_PROVIDER", "off")]);
    let t = owner(&app).await;
    assert_eq!(set_apps(&app, &t, all_but(&["money"])).await.status, 200);

    let b = "homyboundary";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"bill.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(b"\xff\xd8fakejpeg");
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post("/api/inbox")
        .header("authorization", format!("Bearer {t}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(&app, req).await;
    assert_eq!(status, 201);
    let item: Value = serde_json::from_slice(&bytes).unwrap();
    let id = item["id"].as_str().unwrap().to_string();
    assert!(homy_api::worker::worker(&state).run_once().await.unwrap());

    let file = |target: &str| json!({ "target": target, "title": "Swisscom", "payee": "Swisscom", "amount_minor": 8990 });
    let r = send(
        &app,
        "POST",
        &format!("/api/inbox/{id}/file"),
        Some(&t),
        Some(file("invoice")),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json);

    let r = send(
        &app,
        "POST",
        &format!("/api/inbox/{id}/file"),
        Some(&t),
        Some(file("document")),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["filed_as"], "document");
}
