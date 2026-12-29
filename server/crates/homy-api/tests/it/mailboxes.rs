//! Members connect email addresses (as connected accounts); Homy picks up matching messages into
//! their inbox.

use crate::common;
use axum::Router;
use chrono::{Days, Utc};
use common::{fake_imap::*, *};
use serde_json::{Value, json};
use sqlx::PgPool;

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

/// An address over IMAP, added the only way there is: a connected account with mail.
fn connect_body(imap: &FakeImap, password: &str, monitors: Value, lookback: i32) -> Value {
    json!({
        "provider": "other", "account": imap.user, "password": password,
        "services": ["mail"], "mail_agent_access": "none",
        "servers": {"imap": {"host": "127.0.0.1", "port": imap.port, "tls": false}},
        "mail": {"monitors": monitors, "lookback_days": lookback},
    })
}

/// Connect the address; its mailbox id.
async fn connect(
    app: &Router,
    token: &str,
    imap: &FakeImap,
    monitors: Value,
    lookback: i32,
) -> String {
    let r = send(
        app,
        "POST",
        "/api/connections",
        Some(token),
        Some(connect_body(imap, &imap.password, monitors, lookback)),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["mailbox_id"].as_str().unwrap().to_string()
}

async fn email_items(app: &Router, token: &str) -> Vec<Value> {
    let r = send(app, "GET", "/api/inbox?status=all", Some(token), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["source"] == "email")
        .cloned()
        .collect()
}

/// "Check now" on the connected account of mailbox `id`.
async fn check(app: &Router, state: &homy_api::state::AppState, token: &str, id: &str) {
    let r = send(app, "GET", "/api/connections", Some(token), None).await;
    let c = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["mailbox_id"] == id)
        .unwrap_or_else(|| panic!("no connection for {id}: {:?}", r.json))["id"]
        .as_str()
        .unwrap()
        .to_string();
    let r = send(
        app,
        "POST",
        &format!("/api/connections/{c}/check"),
        Some(token),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    drain(state, 50).await;
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn bills_from_a_monitored_sender_reach_the_inbox_once(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let imap = FakeImap::start("me@example.com", "app-pass").await;

    // A wrong password is refused and nothing is saved.
    let r = send(
        &app,
        "POST",
        "/api/connections",
        Some(&t),
        Some(connect_body(&imap, "nope", json!([]), 0)),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    let r = send(&app, "GET", "/api/mailboxes", Some(&t), None).await;
    assert_eq!(r.json["mailboxes"], json!([]));
    assert_eq!(
        r.json["kinds"],
        json!(["invitations", "bank_statements", "bills", "documents"])
    );

    // Mail already there isn't read when there is nothing to look back on.
    imap.deliver(
        mail(
            "old",
            "Assura <factures@assura.ch>",
            "Ancienne facture",
            Some("old.pdf"),
        ),
        Utc::now().date_naive(),
    );
    let id = connect(
        &app,
        &t,
        &imap,
        json!([{"kind": "bills", "from": "assura"}]),
        0,
    )
    .await;
    let r = send(
        &app,
        "POST",
        "/api/connections",
        Some(&t),
        Some(connect_body(&imap, "app-pass", json!([]), 0)),
    )
    .await;
    // The same address again signs the same account in again: still one address.
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["mailbox_id"], id.as_str());
    let r = send(&app, "GET", "/api/mailboxes", Some(&t), None).await;
    assert_eq!(r.json["mailboxes"].as_array().unwrap().len(), 1);
    drain(&state, 50).await;
    assert!(email_items(&app, &t).await.is_empty());

    let today = Utc::now().date_naive();
    imap.deliver(
        mail(
            "a1",
            "Assura <factures@assura.ch>",
            "Votre facture",
            Some("facture.pdf"),
        ),
        today,
    );
    imap.deliver(
        mail("m1", "Migros <news@migros.ch>", "Promo", Some("promo.pdf")),
        today,
    );
    imap.deliver(
        mail("a2", "Assura <factures@assura.ch>", "Rappel", None),
        today,
    );
    check(&app, &state, &t, &id).await;

    let items = email_items(&app, &t).await;
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0]["filename"], "facture.pdf");
    assert!(items[0]["note"].as_str().unwrap().contains("Votre facture"));

    let r = send(
        &app,
        "GET",
        &format!("/api/mailboxes/{id}/messages"),
        Some(&t),
        None,
    )
    .await;
    let msgs = r.json.as_array().unwrap();
    assert_eq!(msgs.len(), 2, "only matching messages are kept: {msgs:?}");
    let status: Vec<&str> = msgs.iter().map(|m| m["status"].as_str().unwrap()).collect();
    assert!(
        status.contains(&"handled") && status.contains(&"ignored"),
        "{status:?}"
    );

    // Checking again, or after the folder is rebuilt, picks up nothing twice.
    check(&app, &state, &t, &id).await;
    imap.rebuild();
    check(&app, &state, &t, &id).await;
    check(&app, &state, &t, &id).await;
    assert_eq!(email_items(&app, &t).await.len(), 1);
    let r = send(&app, "GET", "/api/mailboxes", Some(&t), None).await;
    assert_eq!(r.json["mailboxes"][0]["last_error"], Value::Null);
    assert!(r.json["mailboxes"][0]["last_checked_at"].is_string());

    // Paused: not checked.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/mailboxes/{id}"),
        Some(&t),
        Some(json!({"paused": true})),
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["paused"], true);

    // A wrong password later shows on the address.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/mailboxes/{id}"),
        Some(&t),
        Some(json!({"password": "nope"})),
    )
    .await;
    assert_eq!(r.status, 400);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn look_back_reads_recent_mail_on_the_first_check(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let imap = FakeImap::start("me@example.com", "pw").await;
    let today = Utc::now().date_naive();
    imap.deliver(
        mail("x40", "a@b.ch", "Old bill", Some("old.pdf")),
        today - Days::new(40),
    );
    imap.deliver(
        mail("x10", "a@b.ch", "Recent bill", Some("recent.pdf")),
        today - Days::new(10),
    );
    connect(&app, &t, &imap, json!([{"kind": "documents"}]), 30).await;
    drain(&state, 50).await;
    let items = email_items(&app, &t).await;
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0]["filename"], "recent.pdf");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn addresses_are_private_and_follow_apps(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let ann = member(&app, &t, "ann@example.com").await;
    let imap = FakeImap::start("ann@example.com", "pw").await;
    let id = connect(&app, &ann, &imap, json!([{"kind": "bills"}]), 0).await;

    // The owner sees nothing of Ann's address.
    let r = send(&app, "GET", "/api/mailboxes", Some(&t), None).await;
    assert_eq!(r.json["mailboxes"], json!([]));
    for (m, path) in [
        ("GET", format!("/api/mailboxes/{id}/messages")),
        ("PATCH", format!("/api/mailboxes/{id}")),
    ] {
        assert_eq!(
            send(&app, m, &path, Some(&t), Some(json!({}))).await.status,
            404,
            "{m} {path}"
        );
    }

    // Money off: bills are no longer offered nor picked up.
    let r = send(&app, "PUT", "/api/households/current/apps", Some(&t), Some(json!({"enabled": ["documents", "calendar", "contacts", "shopping", "photos", "chores"]}))).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(&app, "GET", "/api/mailboxes", Some(&ann), None).await;
    assert_eq!(r.json["kinds"], json!(["invitations", "documents"]));
    let r = send(
        &app,
        "PATCH",
        &format!("/api/mailboxes/{id}"),
        Some(&ann),
        Some(json!({"monitors": [{"kind": "bills"}]})),
    )
    .await;
    assert_eq!(r.status, 400);
    imap.deliver(
        mail("b1", "x@y.ch", "Bill", Some("bill.pdf")),
        Utc::now().date_naive(),
    );
    check(&app, &state, &ann, &id).await;
    assert!(email_items(&app, &ann).await.is_empty());

    // Private networks off: a local server is refused.
    let r = send(
        &app,
        "PATCH",
        "/api/instance/settings",
        Some(&t),
        Some(json!({"storage_private_networks": false})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let other = FakeImap::start("ann2@example.com", "pw").await;
    let r = send(
        &app,
        "POST",
        "/api/connections",
        Some(&ann),
        Some(connect_body(&other, "pw", json!([]), 0)),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn addresses_are_added_only_as_connected_accounts(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let imap = FakeImap::start("me@example.com", "pw").await;
    // The old ways in are gone: adding an address directly, its own sign-in, removing or
    // checking it apart from its account, and the installation's mail-only OAuth clients.
    let r = send(
        &app,
        "POST",
        "/api/mailboxes",
        Some(&t),
        Some(
            json!({"address": "me@example.com", "host": "127.0.0.1", "port": imap.port,
                    "tls": false, "password": "pw"}),
        ),
    )
    .await;
    assert_eq!(r.status, 405, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/mailboxes/oauth/google",
        Some(&t),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, 404, "{:?}", r.json);
    let r = send(&app, "GET", "/api/instance/mail-sign-in", Some(&t), None).await;
    assert_eq!(r.status, 404, "{:?}", r.json);

    let id = connect(&app, &t, &imap, json!([]), 0).await;
    let r = send(
        &app,
        "DELETE",
        &format!("/api/mailboxes/{id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 405, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        &format!("/api/mailboxes/{id}/check"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 404, "{:?}", r.json);
    let r = send(&app, "GET", "/api/mailboxes", Some(&t), None).await;
    assert_eq!(r.json["mailboxes"][0]["id"], id.as_str());
    assert!(r.json.get("sign_in").is_none(), "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_member_browses_the_folders_of_their_address(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let ana = member(&app, &t, "ana@example.com").await;
    let imap = FakeImap::start("me@example.com", "app-pass").await;
    let id = connect(&app, &t, &imap, json!([]), 0).await;
    let uri = format!("/api/mailboxes/{id}/folders");

    let r = send(&app, "GET", &uri, Some(&t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let find = |path: &str| {
        let all = r.json.as_array().unwrap();
        all.iter().find(|f| f["path"] == path).cloned().unwrap()
    };
    assert_eq!(find("INBOX")["selectable"], true);
    assert_eq!(find("Maison")["selectable"], false);
    assert_eq!(
        find("Maison/Reçus"),
        json!({"name": "Reçus", "path": "Maison/Reçus", "parent": "Maison", "selectable": true})
    );

    // Someone else's address.
    let other = send(&app, "GET", &uri, Some(&ana), None).await;
    assert_eq!(other.status, 404);

    // The chosen folder is opened under the server's name for it.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/mailboxes/{id}"),
        Some(&t),
        Some(json!({
            "folder": "Maison/Reçus",
            "monitors": [{"kind": "bills", "from": "", "subject": ""}]
        })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    check(&app, &state, &t, &id).await;
    assert_eq!(imap.last_selected().as_deref(), Some("Maison/Re&AOc-us"));
}
