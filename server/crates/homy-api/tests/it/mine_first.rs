//! Mine is the normal space: what a member adds without naming a space is theirs, in every app.

use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn two(app: &Router) -> (String, String) {
    let t = owner(app).await;
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let r = register(app, "ana@example.com", inv.json["code"].as_str()).await;
    (t, r.json["token"].as_str().unwrap().to_string())
}

async fn post(app: &Router, token: &str, path: &str, body: Value) -> Value {
    let r = send(app, "POST", path, Some(token), Some(body)).await;
    assert!((200..300).contains(&r.status), "{path}: {:?}", r.json);
    r.json
}

async fn space_id(app: &Router, token: &str, kind: &str) -> Value {
    let r = send(app, "GET", "/api/spaces", Some(token), None).await;
    r.json
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["kind"] == kind)
        .unwrap()["id"]
        .clone()
}

/// Upload a text file to `path` with form fields.
async fn upload(app: &Router, token: &str, path: &str, fields: &[(&str, &str)]) -> Value {
    let b = "homyboundary";
    let mut body = String::new();
    for (k, v) in fields {
        body += &format!("--{b}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n");
    }
    body += &format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"note.txt\"\r\n\
         Content-Type: text/plain\r\n\r\nhello {fields:?}\r\n--{b}--\r\n"
    );
    let req = Request::post(path)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    let json: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, 201, "{path}: {json:?}");
    json
}

/// One new item of each app: the path to add it, its body, and where one is read.
fn items() -> Vec<(&'static str, Value)> {
    vec![
        ("/api/shopping/lists", json!({"name": "Presents"})),
        (
            "/api/events",
            json!({"title": "Doctor", "starts_at": "2027-01-12T09:00:00Z"}),
        ),
        ("/api/calendars", json!({"name": "Sport"})),
        ("/api/contacts", json!({"name": "Zoé Martin"})),
        ("/api/contact-books", json!({"name": "Work"})),
        (
            "/api/invoices",
            json!({"payee": "Garage", "amount_minor": 5000}),
        ),
        (
            "/api/subscriptions",
            json!({"name": "Magazine", "amount_minor": 900, "interval": "month"}),
        ),
        (
            "/api/accounts",
            json!({"name": "Savings", "kind": "savings"}),
        ),
        (
            "/api/money/goals",
            json!({"name": "Bike", "target_minor": 100_000}),
        ),
        ("/api/folders", json!({"name": "Papers"})),
        ("/api/albums", json!({"name": "Zermatt"})),
    ]
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_new_item_is_the_members_own(db: PgPool) {
    let app = test_app(db);
    let (_, ana) = two(&app).await;
    let mine = space_id(&app, &ana, "personal").await;
    for (path, body) in items() {
        let r = post(&app, &ana, path, body).await;
        assert_eq!(r["space_id"], mine, "{path}: {r:?}");
    }
    let doc = upload(&app, &ana, "/api/documents", &[]).await;
    assert_eq!(doc["space_id"], mine);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn others_see_it_only_once_it_is_shared(db: PgPool) {
    let app = test_app(db);
    let (owner, ana) = two(&app).await;
    let inv = json!({"payee": "Garage", "amount_minor": 5000});
    let private = post(&app, &ana, "/api/invoices", inv.clone()).await;
    let mut shared = inv;
    shared["space"] = json!("family");
    let shared = post(&app, &ana, "/api/invoices", shared).await;
    for (item, status) in [(&private, 404), (&shared, 200)] {
        let path = format!("/api/invoices/{}", item["id"].as_str().unwrap());
        let r = send(&app, "GET", &path, Some(&owner), None).await;
        assert_eq!(r.status, status, "{path}");
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_member_may_share_by_default(db: PgPool) {
    let app = test_app(db);
    // The owner: only owners and admins add calendars and books to Family.
    let (t, _) = two(&app).await;
    let family = family_space(&app, &t).await;
    let r = send(
        &app,
        "PATCH",
        "/api/me/preferences",
        Some(&t),
        Some(json!({"default_space": "family"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    for (path, body) in items() {
        let r = post(&app, &t, path, body).await;
        assert_eq!(r["space_id"], family, "{path}: {r:?}");
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_item_added_in_a_folder_goes_with_it(db: PgPool) {
    let app = test_app(db);
    let (_, ana) = two(&app).await;
    let family = family_space(&app, &ana).await;
    let folder = post(
        &app,
        &ana,
        "/api/folders",
        json!({"name": "House", "space": "family"}),
    )
    .await;
    let id = folder["id"].as_str().unwrap();
    let doc = upload(&app, &ana, "/api/documents", &[("folder_id", id)]).await;
    assert_eq!(doc["space_id"], family);
    let sub = post(
        &app,
        &ana,
        "/api/folders",
        json!({"name": "Rent", "parent_id": id}),
    )
    .await;
    assert_eq!(sub["space_id"], family);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_assistant_adds_to_the_members_own_space(db: PgPool) {
    let app = test_app(db);
    let (owner, ana) = two(&app).await;
    let agent = post(&app, &ana, "/api/tokens", json!({"name": "agent"})).await;
    let agent = agent["secret"].as_str().unwrap();
    // Address books are read-only for the assistant until a member opens them.
    let books = send(&app, "GET", "/api/contact-books", Some(&ana), None).await;
    let family = family_space(&app, &ana).await;
    for b in books.json.as_array().unwrap() {
        let token = if b["space_id"] == family {
            &owner
        } else {
            &ana
        };
        let path = format!("/api/contact-books/{}", b["id"].as_str().unwrap());
        let body = json!({"agent_access": "write"});
        let r = send(&app, "PATCH", &path, Some(token), Some(body)).await;
        assert_eq!(r.status, 200, "{:?}", r.json);
    }
    for (name, args) in [
        ("add_contact", json!({"name": "Private Zoé"})),
        (
            "add_contact",
            json!({"name": "Shared Zoé", "space": "family"}),
        ),
        (
            "add_event",
            json!({"title": "Private dinner", "date": "2027-01-12"}),
        ),
        (
            "add_event",
            json!({"title": "Shared dinner", "date": "2027-01-12", "space": "family"}),
        ),
        ("add_bill", json!({"payee": "Private Garage", "amount": 50})),
        (
            "add_bill",
            json!({"payee": "Shared Garage", "amount": 50, "space": "family"}),
        ),
    ] {
        let r = send(
            &app,
            "POST",
            "/mcp?tz=Europe/Zurich",
            Some(agent),
            Some(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                        "params": {"name": name, "arguments": args}})),
        )
        .await;
        assert_ne!(r.json["result"]["isError"], true, "{name}: {:?}", r.json);
    }
    for path in [
        "/api/contacts",
        "/api/events?from=2027-01-01&to=2027-01-31&tz=Europe/Zurich",
        "/api/invoices",
    ] {
        let theirs = send(&app, "GET", path, Some(&owner), None).await;
        let text = theirs.json.to_string();
        assert!(
            text.contains("Shared") && !text.contains("Private"),
            "{path}: {text}"
        );
        let own = send(&app, "GET", path, Some(&ana), None).await;
        assert!(own.json.to_string().contains("Private"), "{path}");
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_agent_that_still_says_private_is_heard(db: PgPool) {
    let app = test_app(db);
    let (owner, ana) = two(&app).await;
    let r = send(
        &app,
        "PATCH",
        "/api/me/preferences",
        Some(&ana),
        Some(json!({"default_space": "family"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let agent = post(&app, &ana, "/api/tokens", json!({"name": "agent"})).await;
    let r = send(
        &app,
        "POST",
        "/mcp?tz=Europe/Zurich",
        agent["secret"].as_str(),
        Some(
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
            "name": "add_event",
            "arguments": {"title": "Therapy", "date": "2027-01-12", "private": true}}}),
        ),
    )
    .await;
    assert_ne!(r.json["result"]["isError"], true, "{:?}", r.json);
    let range = "/api/events?from=2027-01-01&to=2027-01-31&tz=Europe/Zurich";
    let theirs = send(&app, "GET", range, Some(&owner), None).await;
    assert!(!theirs.json.to_string().contains("Therapy"));
    let own = send(&app, "GET", range, Some(&ana), None).await;
    assert!(own.json.to_string().contains("Therapy"));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_bill_filed_from_the_inbox_is_the_senders(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[("HOMY_AI_PROVIDER", "off")]);
    let (_, ana) = two(&app).await;
    let mine = space_id(&app, &ana, "personal").await;
    let item = upload(&app, &ana, "/api/inbox", &[]).await;
    drain(&state, 20).await;
    let r = post(
        &app,
        &ana,
        &format!("/api/inbox/{}/file", item["id"].as_str().unwrap()),
        json!({"target": "invoice", "payee": "Swisscom", "amount_minor": 8450}),
    )
    .await;
    let bill = send(
        &app,
        "GET",
        &format!("/api/invoices/{}", r["filed_id"].as_str().unwrap()),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(bill.json["space_id"], mine, "{:?}", bill.json);
}
