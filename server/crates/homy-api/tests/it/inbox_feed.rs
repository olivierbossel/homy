//! What waits in the Inbox beside files: each source only for who may answer, and gone once answered.

use crate::common;
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn join(app: &Router, owner: &str, email: &str, invite: Value) -> String {
    let uri = "/api/households/current/invites";
    let inv = send(app, "POST", uri, Some(owner), Some(invite)).await;
    let r = register(app, email, inv.json["code"].as_str()).await;
    r.json["token"].as_str().unwrap().to_string()
}

/// The entries of one kind that wait for this member.
async fn waiting(app: &Router, t: &str, kind: &str) -> Vec<Value> {
    let r = send(app, "GET", "/api/inbox/feed", Some(t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let all = r.json["entries"].as_array().unwrap().clone();
    all.into_iter()
        .map(|e| e["thing"].clone())
        .filter(|t| t["kind"] == kind)
        .collect()
}

async fn apps_on(app: &Router, t: &str, enabled: Value) {
    let uri = "/api/households/current/apps";
    let r = send(
        app,
        "PUT",
        uri,
        Some(t),
        Some(json!({ "enabled": enabled })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn what_a_child_asks_waits_for_a_guardian(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let ana = join(&app, &mom, "ana@example.com", json!({"role": "member"})).await;
    let child = json!({"role": "member", "profile": "child"});
    let leo = join(&app, &mom, "leo@example.com", child).await;

    // A chore ticked.
    let new = json!({"title": "Feed the cat", "reward_minor": 200});
    let r = send(&app, "POST", "/api/chores", Some(&mom), Some(new)).await;
    let tick = format!("/api/chores/{}/done", r.json["id"].as_str().unwrap());
    assert!(send(&app, "POST", &tick, Some(&leo), None).await.status < 300);
    // A link to their calendar.
    let mine = json!({"name": "Football", "space": "mine"});
    let cal = send(&app, "POST", "/api/calendars", Some(&leo), Some(mine)).await;
    let ask = json!({"calendar_ids": [cal.json["id"]]});
    let link = send(&app, "POST", "/api/calendar-shares", Some(&leo), Some(ask)).await;
    assert_eq!(link.json["status"], "pending", "{:?}", link.json);

    for who in [&ana, &leo] {
        assert!(waiting(&app, who, "chore").await.is_empty());
        assert!(waiting(&app, who, "link").await.is_empty());
    }
    let chores = waiting(&app, &mom, "chore").await;
    assert_eq!(chores.len(), 1);
    assert_eq!(chores[0]["chore"]["title"], "Feed the cat");
    let links = waiting(&app, &mom, "link").await;
    assert_eq!(links.len(), 1);
    assert_eq!(links[0]["link"]["of"], "calendar");
    assert_eq!(links[0]["link"]["name"], "Football");
    assert_eq!(links[0]["link"]["owner_name"], "leo");

    // With the app off, nothing of it waits; on again, it is still there to answer.
    apps_on(&app, &mom, json!(["documents"])).await;
    assert!(waiting(&app, &mom, "chore").await.is_empty());
    assert!(waiting(&app, &mom, "link").await.is_empty());
    apps_on(&app, &mom, json!(["documents", "chores", "calendar"])).await;

    let yes = || Some(json!({"approve": true}));
    let id = chores[0]["chore"]["completion_id"].as_str().unwrap();
    let uri = format!("/api/chores/completions/{id}");
    assert_eq!(
        send(&app, "POST", &uri, Some(&mom), yes()).await.status,
        204
    );
    let id = links[0]["link"]["id"].as_str().unwrap();
    let uri = format!("/api/calendar-shares/{id}/decision");
    assert_eq!(
        send(&app, "POST", &uri, Some(&mom), yes()).await.status,
        204
    );
    assert!(waiting(&app, &mom, "chore").await.is_empty());
    assert!(waiting(&app, &mom, "link").await.is_empty());

    // A link the child stops before the answer has nothing left to answer.
    let ask = json!({"calendar_ids": [cal.json["id"]]});
    let link = send(&app, "POST", "/api/calendar-shares", Some(&leo), Some(ask)).await;
    assert_eq!(waiting(&app, &mom, "link").await.len(), 1);
    let uri = format!("/api/calendar-shares/{}", link.json["id"].as_str().unwrap());
    assert_eq!(
        send(&app, "DELETE", &uri, Some(&leo), None).await.status,
        204
    );
    assert!(waiting(&app, &mom, "link").await.is_empty());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_regular_payment_is_suggested_until_the_member_ignores_it(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let ana = join(&app, &mom, "ana@example.com", json!({"role": "member"})).await;
    let today = chrono::Utc::now().date_naive();
    for months in 1..=3 {
        let day = today - chrono::Months::new(months);
        let bill = json!({"payee": "Swisscom", "amount_minor": 8450, "issue_date": day, "space": "family"});
        let r = send(&app, "POST", "/api/invoices", Some(&mom), Some(bill)).await;
        assert_eq!(r.status, 201, "{:?}", r.json);
    }
    // Fuel comes back too, but never at the same price: the page of subscriptions suggests it, not the Inbox.
    for (months, amount) in [(1, 8500), (2, 8800), (3, 8300)] {
        let day = today - chrono::Months::new(months);
        let bill =
            json!({"payee": "Shell", "amount_minor": amount, "issue_date": day, "space": "family"});
        send(&app, "POST", "/api/invoices", Some(&mom), Some(bill)).await;
    }
    let r = send(
        &app,
        "GET",
        "/api/subscriptions/suggestions",
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.json.as_array().unwrap().len(), 2, "{:?}", r.json);
    let found = waiting(&app, &mom, "subscription").await;
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["suggestion"]["name"], "Swisscom");

    // Ignored by one member, whatever the case; the other still sees it.
    let uri = "/api/subscriptions/suggestions/ignore";
    let it = json!({"name": "SWISSCOM", "currency": "CHF"});
    assert_eq!(
        send(&app, "POST", uri, Some(&mom), Some(it)).await.status,
        204
    );
    assert!(waiting(&app, &mom, "subscription").await.is_empty());
    assert_eq!(waiting(&app, &ana, "subscription").await.len(), 1);
    // Followed, it leaves for everyone.
    let sub = json!({"name": "Swisscom", "amount_minor": 8450, "space": "family"});
    send(&app, "POST", "/api/subscriptions", Some(&ana), Some(sub)).await;
    assert!(waiting(&app, &ana, "subscription").await.is_empty());
}
