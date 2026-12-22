mod common;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn cat(app: &axum::Router, t: &str, key: &str) -> String {
    let c = send(app, "GET", "/api/categories", Some(t), None).await;
    c.json
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["key"] == key)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .into()
}

async fn tx(app: &axum::Router, t: &str, acc: &str, date: &str, amount: i64, cat: Option<&str>) {
    let r = send(app, "POST", "/api/transactions", Some(t), Some(json!({
        "account_id": acc, "booked_on": date, "amount_minor": amount, "description": "x", "category_id": cat
    }))).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn month_view_suggestions_history(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let acc = |name: &'static str| {
        let app = app.clone();
        let t = t.clone();
        async move {
            send(
                &app,
                "POST",
                "/api/accounts",
                Some(&t),
                Some(json!({"name": name})),
            )
            .await
            .json["id"]
                .as_str()
                .unwrap()
                .to_string()
        }
    };
    let checking = acc("Compte").await;
    let groceries = cat(&app, &t, "groceries").await;
    let salary = cat(&app, &t, "salary").await;

    tx(&app, &t, &checking, "2026-12-03", -4510, Some(&groceries)).await;
    tx(&app, &t, &checking, "2026-12-04", -1820, Some(&groceries)).await;
    tx(&app, &t, &checking, "2026-12-05", 500, Some(&groceries)).await;
    tx(&app, &t, &checking, "2026-12-06", -999, None).await;
    tx(&app, &t, &checking, "2026-12-25", 650000, Some(&salary)).await;
    for (m, amount) in [
        ("2026-09-10", -30000),
        ("2026-10-10", -33000),
        ("2026-11-10", -36000),
    ] {
        tx(&app, &t, &checking, m, amount, Some(&groceries)).await;
    }

    let set = send(
        &app,
        "PUT",
        &format!("/api/budget/{groceries}"),
        Some(&t),
        Some(json!({"amount_minor": 80000})),
    )
    .await;
    assert_eq!(set.status, 204);
    let bad = send(
        &app,
        "PUT",
        &format!("/api/budget/{salary}"),
        Some(&t),
        Some(json!({"amount_minor": 1})),
    )
    .await;
    assert_eq!(bad.status, 400);

    let m = send(
        &app,
        "GET",
        "/api/budget?month=2026-12&today=2026-12-22",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(m.status, 200, "{:?}", m.json);
    let g = m.json["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["category_id"] == groceries.as_str())
        .unwrap();
    assert_eq!(g["planned_minor"], 80000);
    assert_eq!(g["spent_minor"], 5830);
    assert_eq!(m.json["uncategorized_minor"], 999);
    assert_eq!(m.json["spent_minor"], 5830 + 999);
    assert_eq!(m.json["income_minor"], 650000);
    assert_eq!(m.json["days_elapsed"], 22);
    assert_eq!(m.json["days_in_month"], 31);

    let s = send(
        &app,
        "GET",
        "/api/budget/suggestions?month=2026-12",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(s.json[0]["category_id"], groceries.as_str());
    assert_eq!(s.json[0]["amount_minor"], 33000);

    let h = send(
        &app,
        "GET",
        "/api/budget/history?month=2026-12&months=4",
        Some(&t),
        None,
    )
    .await;
    let h = h.json.as_array().unwrap();
    assert_eq!(h.len(), 4);
    assert_eq!(h[0]["month"], "2026-09-01");
    assert_eq!(h[0]["spent_minor"], 30000);
    assert_eq!(h[3]["income_minor"], 650000);

    let d = send(
        &app,
        "DELETE",
        &format!("/api/budget/{groceries}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(d.status, 204);
    let m = send(&app, "GET", "/api/budget?month=2026-12", Some(&t), None).await;
    let g = m.json["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["category_id"] == groceries.as_str())
        .unwrap();
    assert_eq!(g["planned_minor"], Value::Null);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn transfers_are_not_spending(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let mk = |n: &'static str| json!({"name": n});
    let a = send(&app, "POST", "/api/accounts", Some(&t), Some(mk("A")))
        .await
        .json["id"]
        .as_str()
        .unwrap()
        .to_string();
    let b = send(&app, "POST", "/api/accounts", Some(&t), Some(mk("B")))
        .await
        .json["id"]
        .as_str()
        .unwrap()
        .to_string();
    let boundary = "x";
    for (acc, line) in [
        (&a, "2026-12-01,Transfer to savings,-500.00"),
        (&b, "2026-12-02,Transfer from checking,500.00"),
    ] {
        let body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"s.csv\"\r\n\r\nDate,Description,Amount\n{line}\n\r\n--{boundary}--\r\n"
        );
        let req = axum::http::Request::post(format!("/api/accounts/{acc}/import"))
            .header("authorization", format!("Bearer {t}"))
            .header(
                "content-type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(axum::body::Body::from(body))
            .unwrap();
        let (s, _, _) = send_raw(&app, req).await;
        assert_eq!(s, 200);
    }
    let m = send(&app, "GET", "/api/budget?month=2026-12", Some(&t), None).await;
    assert_eq!(m.json["spent_minor"], 0);
    assert_eq!(m.json["income_minor"], 0);
}
