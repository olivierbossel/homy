use crate::common;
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
                Some(json!({"name": name, "space": "family"})),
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

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn month_amounts_planned_costs_and_rollover(db: PgPool) {
    use chrono::{Datelike, Months, Utc};
    let app = test_app(db);
    let t = owner(&app).await;
    let acc = send(
        &app,
        "POST",
        "/api/accounts",
        Some(&t),
        Some(json!({"name": "Compte", "space": "family"})),
    )
    .await
    .json["id"]
        .as_str()
        .unwrap()
        .to_string();
    let groceries = cat(&app, &t, "groceries").await;
    let insurance = cat(&app, &t, "insurance").await;
    let leisure = cat(&app, &t, "leisure").await;
    let salary = cat(&app, &t, "salary").await;
    // Rollover counts from the month it is turned on: this month, then the next one.
    let now = Utc::now().date_naive().with_day(1).unwrap();
    let next = now + Months::new(1);
    let key = |d: chrono::NaiveDate| d.format("%Y-%m").to_string();
    let day = |d: chrono::NaiveDate, n: u32| d.with_day(n).unwrap().to_string();

    let r = send(
        &app,
        "PUT",
        &format!("/api/budget/{groceries}?space=family"),
        Some(&t),
        Some(json!({"amount_minor": 50000, "rollover": true})),
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);
    tx(&app, &t, &acc, &day(now, 2), -40000, Some(&groceries)).await;
    tx(&app, &t, &acc, &day(next, 3), -12000, Some(&groceries)).await;
    tx(&app, &t, &acc, &day(next, 4), -2500, None).await;

    // A bigger month: December has the holidays.
    let r = send(
        &app,
        "PUT",
        &format!("/api/budget/{groceries}/months/{}?space=family", key(next)),
        Some(&t),
        Some(json!({"amount_minor": 70000})),
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);

    // A yearly cost saved for each month, and a one-off in that month.
    let due = next + Months::new(2);
    let r = send(
        &app,
        "POST",
        "/api/budget/items?space=family",
        Some(&t),
        Some(
            json!({"category_id": insurance, "name": "Car insurance", "amount_minor": 120000,
                    "month": due.to_string(), "repeat": "yearly", "spread": true}),
        ),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["starts"], now.to_string());
    let trip = send(
        &app,
        "POST",
        "/api/budget/items?space=family",
        Some(&t),
        Some(
            json!({"category_id": leisure, "name": "Ski weekend", "amount_minor": 30000,
                    "month": day(next, 15)}),
        ),
    )
    .await;
    assert_eq!(trip.status, 201, "{:?}", trip.json);
    let trip_id = trip.json["id"].as_str().unwrap().to_string();
    for bad in [
        json!({"category_id": leisure, "name": "x", "amount_minor": 0, "month": due.to_string()}),
        json!({"category_id": salary, "name": "x", "amount_minor": 10, "month": due.to_string()}),
        json!({"category_id": leisure, "name": " ", "amount_minor": 10, "month": due.to_string()}),
    ] {
        let r = send(
            &app,
            "POST",
            "/api/budget/items?space=family",
            Some(&t),
            Some(bad),
        )
        .await;
        assert_eq!(r.status, 400, "{:?}", r.json);
    }
    let items = send(&app, "GET", "/api/budget/items", Some(&t), None).await;
    assert_eq!(items.json.as_array().unwrap().len(), 2);

    let b = send(
        &app,
        "GET",
        &format!("/api/budget?month={}&today={}", key(next), day(next, 15)),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(b.status, 200, "{:?}", b.json);
    let line = |c: &str| {
        b.json["lines"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["category_id"] == c)
            .cloned()
            .unwrap_or_else(|| panic!("no line for {c}: {:?}", b.json))
    };
    let g = line(&groceries);
    assert_eq!(g["monthly_minor"], 50000);
    assert_eq!(g["override_minor"], 70000);
    assert_eq!(g["planned_minor"], 70000);
    assert_eq!(g["rollover"], true);
    // 100 left from this month.
    assert_eq!(g["carried_minor"], 10000);
    assert_eq!(g["available_minor"], 80000);
    assert_eq!(g["spent_minor"], 12000);
    assert_eq!(g["last_month_minor"], 40000);
    let days = b.json["days_in_month"].as_i64().unwrap();
    assert_eq!(g["projected_minor"], 12000 * days / 15);
    let i = line(&insurance);
    assert_eq!(i["items_minor"], 10000);
    assert_eq!(i["planned_minor"], 10000);
    assert!(i["monthly_minor"].is_null());
    assert_eq!(line(&leisure)["planned_minor"], 30000);
    assert_eq!(b.json["planned_minor"], 80000 + 10000 + 30000);
    // What is left to sort.
    assert_eq!(b.json["uncategorized"][0]["amount_minor"], -2500);
    assert_eq!(b.json["uncategorized_minor"], 2500);

    // Back to the usual amount; the one-off cancelled.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/budget/{groceries}/months/{}?space=family", key(next)),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let r = send(
        &app,
        "PATCH",
        &format!("/api/budget/items/{trip_id}"),
        Some(&t),
        Some(json!({"amount_minor": 45000})),
    )
    .await;
    assert_eq!(r.json["amount_minor"], 45000);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/budget/items/{trip_id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let b = send(
        &app,
        "GET",
        &format!("/api/budget?month={}", key(next)),
        Some(&t),
        None,
    )
    .await;
    let lines = b.json["lines"].as_array().unwrap();
    let g = lines
        .iter()
        .find(|l| l["category_id"] == groceries)
        .unwrap();
    assert_eq!(g["planned_minor"], 50000);
    assert!(g["override_minor"].is_null());
    assert!(!lines.iter().any(|l| l["category_id"] == leisure));

    // Rollover off: nothing carried.
    send(
        &app,
        "PUT",
        &format!("/api/budget/{groceries}?space=family"),
        Some(&t),
        Some(json!({"amount_minor": 50000, "rollover": false})),
    )
    .await;
    let b = send(
        &app,
        "GET",
        &format!("/api/budget?month={}", key(next)),
        Some(&t),
        None,
    )
    .await;
    let g = b.json["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["category_id"] == groceries)
        .unwrap()
        .clone();
    assert_eq!(g["carried_minor"], 0);
    assert_eq!(g["rollover"], false);
}
