use crate::common;
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Owner, an adult member and a child; returns tokens and the child's id.
async fn family(app: &Router) -> (String, String, String, String) {
    let t = owner(app).await;
    let mut out = vec![];
    for (email, profile) in [("ana@example.com", "adult"), ("leo@example.com", "child")] {
        let inv = send(
            app,
            "POST",
            "/api/households/current/invites",
            Some(&t),
            Some(json!({"role": "member", "profile": profile})),
        )
        .await;
        let r = register(app, email, inv.json["code"].as_str()).await;
        out.push((
            r.json["token"].as_str().unwrap().to_string(),
            r.json["user"]["id"].as_str().unwrap().to_string(),
        ));
    }
    let (ana, _) = out.remove(0);
    let (leo, leo_id) = out.remove(0);
    (t, ana, leo, leo_id)
}

fn chore<'a>(board: &'a Value, title: &str) -> &'a Value {
    board["chores"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["title"] == title)
        .unwrap_or_else(|| panic!("no chore {title} in {board}"))
}

const DAY: &str = "today=2026-12-22";

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_childs_chore_pays_once_a_parent_approves(db: PgPool) {
    let app = test_app(db);
    let (t, ana, leo, leo_id) = family(&app).await;

    // Only parents set chores.
    let r = send(
        &app,
        "POST",
        "/api/chores",
        Some(&ana),
        Some(json!({"title": "Dishes"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "POST",
        "/api/chores",
        Some(&t),
        Some(json!({"title": "Feed the cat", "assignee_id": leo_id, "reward_minor": 200, "repeats": "daily"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let cat = r.json["id"].as_str().unwrap().to_string();
    send(
        &app,
        "POST",
        "/api/chores",
        Some(&t),
        Some(json!({"title": "Take out the bins"})),
    )
    .await;

    // Ana can't tick Léo's chore.
    let r = send(
        &app,
        "POST",
        &format!("/api/chores/{cat}/done?{DAY}"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.status, 403);

    // Léo ticks it: it waits.
    let r = send(
        &app,
        "POST",
        &format!("/api/chores/{cat}/done?{DAY}"),
        Some(&leo),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let r = send(
        &app,
        "POST",
        &format!("/api/chores/{cat}/done?{DAY}"),
        Some(&leo),
        None,
    )
    .await;
    assert_eq!(r.status, 409);
    let b = send(&app, "GET", &format!("/api/chores?{DAY}"), Some(&leo), None).await;
    assert_eq!(chore(&b.json, "Feed the cat")["done"]["status"], "pending");
    assert_eq!(b.json["pending"], json!([]));

    let b = send(&app, "GET", &format!("/api/chores?{DAY}"), Some(&t), None).await;
    let pending = b.json["pending"].as_array().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["done_by_name"], "leo");
    let completion = pending[0]["completion_id"].as_str().unwrap();

    // Approved: the reward is in Léo's pocket.
    let r = send(
        &app,
        "POST",
        &format!("/api/chores/completions/{completion}?{DAY}"),
        Some(&t),
        Some(json!({"approve": true})),
    )
    .await;
    assert_eq!(r.status, 204);
    let p = send(&app, "GET", &format!("/api/pocket?{DAY}"), Some(&leo), None).await;
    assert_eq!(p.json.as_array().unwrap().len(), 1);
    assert_eq!(p.json[0]["balance_minor"], 200);

    // Tomorrow the daily chore is to do again.
    let b = send(
        &app,
        "GET",
        "/api/chores?today=2026-12-23",
        Some(&leo),
        None,
    )
    .await;
    assert!(chore(&b.json, "Feed the cat")["done"].is_null());

    // An adult's tick counts at once, with no reward and nothing to approve.
    let b = send(&app, "GET", &format!("/api/chores?{DAY}"), Some(&ana), None).await;
    let bins = chore(&b.json, "Take out the bins")["id"]
        .as_str()
        .unwrap()
        .to_string();
    send(
        &app,
        "POST",
        &format!("/api/chores/{bins}/done?{DAY}"),
        Some(&ana),
        None,
    )
    .await;
    let b = send(&app, "GET", &format!("/api/chores?{DAY}"), Some(&t), None).await;
    assert_eq!(
        chore(&b.json, "Take out the bins")["done"]["status"],
        "approved"
    );
    assert_eq!(b.json["pending"], json!([]));

    // Adults have no pocket money to see.
    let p = send(&app, "GET", &format!("/api/pocket?{DAY}"), Some(&ana), None).await;
    assert_eq!(p.json, json!([]));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn allowances_are_paid_and_children_note_spending(db: PgPool) {
    let app = test_app(db);
    let (t, ana, leo, leo_id) = family(&app).await;
    let allowance = format!("/api/pocket/{leo_id}/allowance");
    let r = send(
        &app,
        "PUT",
        &allowance,
        Some(&leo),
        Some(json!({"amount_minor": 500, "every": "week"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "PUT",
        &format!("{allowance}?{DAY}"),
        Some(&t),
        Some(json!({"amount_minor": 500, "every": "week", "next_on": "2026-12-01"})),
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);

    // Four Tuesdays have come (1, 8, 15, 22 December): 4 × 5.00, paid once.
    for _ in 0..2 {
        let p = send(&app, "GET", &format!("/api/pocket?{DAY}"), Some(&t), None).await;
        assert_eq!(p.json[0]["balance_minor"], 2000, "{:?}", p.json);
        assert_eq!(p.json[0]["allowance"]["next_on"], "2026-12-29");
    }

    // Léo notes what he spent; he can't give himself money.
    let entries = format!("/api/pocket/{leo_id}/entries");
    let r = send(
        &app,
        "POST",
        &format!("{entries}?{DAY}"),
        Some(&leo),
        Some(json!({"amount_minor": 350, "kind": "spend", "note": "Comics"})),
    )
    .await;
    assert_eq!(r.status, 204);
    let r = send(
        &app,
        "POST",
        &entries,
        Some(&leo),
        Some(json!({"amount_minor": 10000, "kind": "gift"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "POST",
        &entries,
        Some(&t),
        Some(json!({"amount_minor": 1000, "kind": "gift", "note": "Birthday"})),
    )
    .await;
    assert_eq!(r.status, 204);

    let p = send(&app, "GET", &format!("/api/pocket?{DAY}"), Some(&leo), None).await;
    assert_eq!(p.json[0]["balance_minor"], 2000 - 350 + 1000);
    let e = send(&app, "GET", &entries, Some(&leo), None).await;
    let kinds: Vec<&str> = e
        .json
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds.iter().filter(|k| **k == "allowance").count(), 4);
    assert!(kinds.contains(&"spend") && kinds.contains(&"gift"));

    // Another adult can't read Léo's pocket.
    let r = send(&app, "GET", &entries, Some(&ana), None).await;
    assert_eq!(r.status, 404);

    // Stopped: nothing more is paid.
    send(&app, "DELETE", &allowance, Some(&t), None).await;
    let p = send(&app, "GET", "/api/pocket?today=2027-02-01", Some(&t), None).await;
    assert_eq!(p.json[0]["balance_minor"], 2650);
    assert!(p.json[0]["allowance"].is_null());
}
