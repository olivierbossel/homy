use crate::common;
use common::*;
use serde_json::json;
use sqlx::PgPool;

const TODAY: &str = "today=2026-12-22";

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn crud_renewals_and_summary(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;

    let netflix = send(&app, "POST", &format!("/api/subscriptions?{TODAY}"), Some(&t), Some(json!({
        "name": "Netflix", "amount_minor": 2290, "interval": "month", "anchor_date": "2026-01-15"
    }))).await;
    assert_eq!(netflix.status, 201, "{:?}", netflix.json);
    assert_eq!(netflix.json["next_renewal"], "2027-01-15");
    assert_eq!(netflix.json["monthly_minor"], 2290);
    assert_eq!(netflix.json["currency"], "CHF");

    let ins = send(
        &app,
        "POST",
        &format!("/api/subscriptions?{TODAY}"),
        Some(&t),
        Some(json!({
            "name": "Assurance ménage", "amount_minor": 24000, "interval": "year",
            "anchor_date": "2026-03-01", "notice_days": 30
        })),
    )
    .await;
    assert_eq!(ins.json["next_renewal"], "2027-03-01");
    assert_eq!(ins.json["cancel_by"], "2027-01-30");
    assert_eq!(ins.json["monthly_minor"], 2000);

    let paused = send(
        &app,
        "POST",
        "/api/subscriptions",
        Some(&t),
        Some(json!({
            "name": "Gym", "amount_minor": 999, "status": "paused"
        })),
    )
    .await;
    assert_eq!(paused.json["next_renewal"], serde_json::Value::Null);

    for bad in [
        json!({"name": "X", "amount_minor": 1, "interval": "daily"}),
        json!({"name": "X", "amount_minor": 1, "interval_count": 0}),
        json!({"name": " ", "amount_minor": 1}),
    ] {
        let r = send(&app, "POST", "/api/subscriptions", Some(&t), Some(bad)).await;
        assert_eq!(r.status, 400);
    }

    let s = send(
        &app,
        "GET",
        &format!("/api/subscriptions/summary?{TODAY}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(s.json["monthly_total"]["CHF"], 4290);
    assert_eq!(s.json["yearly_total"]["CHF"], 2290 * 12 + 24000);
    assert_eq!(s.json["active_count"], 2);
    assert_eq!(s.json["renewals"][0]["name"], "Netflix");
    assert_eq!(s.json["deadlines"].as_array().unwrap().len(), 0);

    let soon = send(
        &app,
        "GET",
        "/api/subscriptions/summary?today=2027-01-10",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(soon.json["deadlines"][0]["name"], "Assurance ménage");

    let id = ins.json["id"].as_str().unwrap();
    let u = send(
        &app,
        "PATCH",
        &format!("/api/subscriptions/{id}?{TODAY}"),
        Some(&t),
        Some(json!({"notice_days": null, "status": "cancelled"})),
    )
    .await;
    assert_eq!(u.status, 200);
    assert_eq!(u.json["cancel_by"], serde_json::Value::Null);
    assert_eq!(u.json["next_renewal"], serde_json::Value::Null);

    let list = send(&app, "GET", "/api/subscriptions", Some(&t), None).await;
    assert_eq!(
        list.json.as_array().unwrap().len(),
        2,
        "cancelled is hidden by default"
    );
    let all = send(&app, "GET", "/api/subscriptions?status=all", Some(&t), None).await;
    assert_eq!(all.json.as_array().unwrap().len(), 3);

    let d = send(
        &app,
        "DELETE",
        &format!("/api/subscriptions/{id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(d.status, 204);
    let gone = send(
        &app,
        "GET",
        &format!("/api/subscriptions/{id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(gone.status, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn suggestions_from_bills(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    for (amount, date) in [
        (8450, "2026-09-30"),
        (8450, "2026-10-31"),
        (8990, "2026-11-30"),
    ] {
        let r = send(
            &app,
            "POST",
            "/api/invoices",
            Some(&t),
            Some(json!({
                "payee": "Swisscom", "amount_minor": amount, "issue_date": date
            })),
        )
        .await;
        assert_eq!(r.status, 201);
    }
    // One-off and irregular payees are ignored.
    send(
        &app,
        "POST",
        "/api/invoices",
        Some(&t),
        Some(json!({"payee": "Garage du Lac", "amount_minor": 68000, "issue_date": "2026-11-02"})),
    )
    .await;

    let s = send(
        &app,
        "GET",
        &format!("/api/subscriptions/suggestions?{TODAY}"),
        Some(&t),
        None,
    )
    .await;
    let list = s.json.as_array().unwrap();
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0]["name"], "Swisscom");
    assert_eq!(list[0]["interval"], "month");
    assert_eq!(list[0]["amount_minor"], 8450);
    assert_eq!(list[0]["anchor_date"], "2026-11-30");

    send(
        &app,
        "POST",
        "/api/subscriptions",
        Some(&t),
        Some(json!({"name": "Swisscom", "amount_minor": 8450})),
    )
    .await;
    let s = send(
        &app,
        "GET",
        "/api/subscriptions/suggestions",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(s.json.as_array().unwrap().len(), 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn household_scoped(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let t = owner(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/subscriptions",
        Some(&t),
        Some(json!({"name": "Spotify", "amount_minor": 1295})),
    )
    .await;
    let id = r.json["id"].as_str().unwrap();
    let other = register(&app, "other@example.com", None).await;
    let o = other.json["token"].as_str().unwrap();
    let g = send(
        &app,
        "GET",
        &format!("/api/subscriptions/{id}"),
        Some(o),
        None,
    )
    .await;
    assert_eq!(g.status, 404);
    let l = send(&app, "GET", "/api/subscriptions", Some(o), None).await;
    assert_eq!(l.json.as_array().unwrap().len(), 0);
}
