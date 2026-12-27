//! Money insights: the forecast, alerts, the month review, and what goes to the chats.

use crate::common;
use axum::{
    Router,
    extract::{Path, State},
    routing::post,
};
use chrono::{TimeZone, Utc};
use common::*;
use homy_core::apps::money::insights;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

type Sent = Arc<Mutex<Vec<Value>>>;

async fn fake_telegram(sent: Sent) -> String {
    async fn method(
        State(sent): State<Sent>,
        Path((_bot, method)): Path<(String, String)>,
        body: axum::Json<Value>,
    ) -> axum::Json<Value> {
        let result = match method.as_str() {
            "getMe" => json!({"id": 1, "is_bot": true, "username": "homy_test_bot"}),
            "sendMessage" => {
                sent.lock().unwrap().push(body.0.clone());
                json!({"message_id": 1})
            }
            _ => json!(true),
        };
        axum::Json(json!({"ok": true, "result": result}))
    }
    let app = Router::new()
        .route("/{bot}/{method}", post(method))
        .with_state(sent);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

async fn account(app: &Router, t: &str, body: Value) -> String {
    let r = send(app, "POST", "/api/accounts", Some(t), Some(body)).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["id"].as_str().unwrap().to_string()
}

async fn cat(app: &Router, t: &str, key: &str) -> String {
    let r = send(app, "GET", "/api/categories", Some(t), None).await;
    r.json
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["key"] == key)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn tx(
    app: &Router,
    t: &str,
    acc: &str,
    day: &str,
    amount: i64,
    payee: &str,
    cat: Option<&str>,
) {
    let r = send(
        app,
        "POST",
        "/api/transactions",
        Some(t),
        Some(
            json!({"account_id": acc, "booked_on": day, "amount_minor": amount,
                    "payee": payee, "category_id": cat}),
        ),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
}

async fn alerts(app: &Router, t: &str, today: &str) -> Vec<Value> {
    let r = send(
        app,
        "GET",
        &format!("/api/money/alerts?today={today}"),
        Some(t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json.as_array().unwrap().clone()
}

fn kinds(a: &[Value]) -> Vec<String> {
    let mut k: Vec<String> = a
        .iter()
        .map(|a| a["kind"].as_str().unwrap().to_string())
        .collect();
    k.sort();
    k
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_forecast_runs_to_the_end_of_the_month(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let acc = account(
        &app,
        &t,
        json!({"name": "Compte", "balance_minor": 300_000, "balance_as_of": "2026-12-05"}),
    )
    .await;
    for m in ["09", "10", "11"] {
        tx(
            &app,
            &t,
            &acc,
            &format!("2026-{m}-25"),
            500_000,
            "Employer SA",
            None,
        )
        .await;
        tx(
            &app,
            &t,
            &acc,
            &format!("2026-{m}-01"),
            -200_000,
            "Régie Immo",
            None,
        )
        .await;
    }
    // December's rent is paid; the salary isn't in yet.
    tx(&app, &t, &acc, "2026-12-01", -200_000, "Régie Immo", None).await;
    tx(&app, &t, &acc, "2026-12-07", -10_000, "Coop", None).await;
    let r = send(
        &app,
        "POST",
        "/api/invoices",
        Some(&t),
        Some(json!({"payee": "Assura", "amount_minor": 400_000, "due_date": "2026-12-20"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/subscriptions",
        Some(&t),
        Some(
            json!({"name": "Swisscom", "amount_minor": 1_500, "interval": "month",
                    "anchor_date": "2026-11-15"}),
        ),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);

    let f = send(
        &app,
        "GET",
        "/api/money/forecast?today=2026-12-10",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(f.status, 200, "{:?}", f.json);
    assert_eq!(f.json["until"], "2026-12-31");
    let a = &f.json["accounts"][0];
    // The bank's balance plus what was booked since: never a sum of all movements.
    assert_eq!(a["balance_minor"], 300_000);
    assert_eq!(a["start_minor"], 290_000);
    let events: Vec<(String, String, i64)> = a["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["on"].as_str().unwrap().to_string(),
                e["kind"].as_str().unwrap().to_string(),
                e["amount_minor"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        events,
        vec![
            ("2026-12-15".into(), "subscription".into(), -1_500),
            ("2026-12-20".into(), "bill".into(), -400_000),
            ("2026-12-25".into(), "income".into(), 500_000),
        ],
        "{a:?}"
    );
    assert_eq!(a["low_minor"], -111_500);
    assert_eq!(a["low_on"], "2026-12-20");
    assert_eq!(a["end_minor"], 388_500);
    assert_eq!(a["below"], false);

    // A warning balance: the forecast goes under it, and it's an alert.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/accounts/{acc}"),
        Some(&t),
        Some(json!({"low_balance_minor": 50_000})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["low_balance_minor"], 50_000);
    let got = alerts(&app, &t, "2026-12-10").await;
    let low: Vec<&Value> = got.iter().filter(|a| a["kind"] == "low_balance").collect();
    assert_eq!(low.len(), 1, "{got:?}");
    assert_eq!(low[0]["amount_minor"], -111_500);
    assert_eq!(low[0]["previous_minor"], 50_000);
    assert_eq!(low[0]["account_id"], acc.as_str());

    // Turned off again.
    send(
        &app,
        "PATCH",
        &format!("/api/accounts/{acc}"),
        Some(&t),
        Some(json!({"low_balance_minor": null})),
    )
    .await;
    let got = alerts(&app, &t, "2026-12-10").await;
    assert!(!got.iter().any(|a| a["kind"] == "low_balance"), "{got:?}");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn alerts_show_what_stands_out(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let acc = account(&app, &t, json!({"name": "Compte", "space": "family"})).await;
    let groceries = cat(&app, &t, "groceries").await;
    for (day, shop) in [
        ("2026-09-10", "Migros"),
        ("2026-10-10", "Coop"),
        ("2026-11-10", "Aldi"),
    ] {
        tx(&app, &t, &acc, day, -30_000, shop, Some(&groceries)).await;
    }
    tx(
        &app,
        &t,
        &acc,
        "2026-12-03",
        -60_000,
        "Lidl",
        Some(&groceries),
    )
    .await;
    tx(&app, &t, &acc, "2026-12-02", -4_990, "Digitec", None).await;
    tx(&app, &t, &acc, "2026-12-03", -4_990, "Digitec", None).await;
    tx(&app, &t, &acc, "2026-12-08", -150_000, "Apple Store", None).await;
    for m in ["10", "11", "12"] {
        tx(
            &app,
            &t,
            &acc,
            &format!("2026-{m}-05"),
            -1_290,
            "Spotify",
            None,
        )
        .await;
    }
    let r = send(
        &app,
        "POST",
        "/api/subscriptions",
        Some(&t),
        Some(
            json!({"name": "Netflix", "amount_minor": 1_590, "interval": "month",
                    "anchor_date": "2026-09-20"}),
        ),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    tx(&app, &t, &acc, "2026-09-20", -1_590, "Netflix", None).await;
    tx(&app, &t, &acc, "2026-10-20", -1_590, "Netflix", None).await;
    tx(&app, &t, &acc, "2026-11-20", -1_890, "Netflix", None).await;

    // A member's own account is theirs alone.
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str())
        .await
        .json["token"]
        .as_str()
        .unwrap()
        .to_string();
    let own = account(&app, &ana, json!({"name": "Ana", "space": "mine"})).await;
    tx(&app, &ana, &own, "2026-12-09", -200_000, "Bijouterie", None).await;

    let got = alerts(&app, &t, "2026-12-10").await;
    assert_eq!(
        kinds(&got),
        [
            "category_spike",
            "double_charge",
            "large_transaction",
            "new_recurring",
            "price_increase"
        ],
        "{got:?}"
    );
    let find = |k: &str| got.iter().find(|a| a["kind"] == k).unwrap().clone();
    let spike = find("category_spike");
    assert_eq!(spike["amount_minor"], 60_000);
    assert_eq!(spike["previous_minor"], 30_000);
    assert_eq!(spike["category_id"], groceries.as_str());
    assert_eq!(find("double_charge")["label"], "Digitec");
    assert_eq!(find("large_transaction")["amount_minor"], 150_000);
    assert_eq!(find("new_recurring")["label"], "Spotify");
    let price = find("price_increase");
    assert_eq!(price["label"], "Netflix");
    assert_eq!(
        (
            price["amount_minor"].as_i64(),
            price["previous_minor"].as_i64()
        ),
        (Some(1_890), Some(1_590))
    );
    assert!(!price["subscription_id"].is_null());
    assert!(!got.iter().any(|a| a["label"] == "Bijouterie"));
    let anas = alerts(&app, &ana, "2026-12-10").await;
    assert!(anas.iter().any(|a| a["label"] == "Bijouterie"), "{anas:?}");

    // Dismissed: gone for the owner only.
    let key = find("double_charge")["key"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        "/api/money/alerts/dismiss",
        Some(&t),
        Some(json!({"key": key})),
    )
    .await;
    assert_eq!(r.status, 204);
    let got = alerts(&app, &t, "2026-12-10").await;
    assert!(!got.iter().any(|a| a["kind"] == "double_charge"));
    assert!(
        alerts(&app, &ana, "2026-12-10")
            .await
            .iter()
            .any(|a| a["kind"] == "double_charge")
    );

    // Large payments off, and a higher bar for Ana.
    let mut s = send(&app, "GET", "/api/money/settings", Some(&t), None)
        .await
        .json;
    assert_eq!(s["large_minor"], 100_000);
    s["large_transaction"] = json!(false);
    let r = send(&app, "PUT", "/api/money/settings", Some(&t), Some(s)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert!(
        !alerts(&app, &t, "2026-12-10")
            .await
            .iter()
            .any(|a| a["kind"] == "large_transaction")
    );
    let mut s = send(&app, "GET", "/api/money/settings", Some(&ana), None)
        .await
        .json;
    s["large_minor"] = json!(500_000);
    send(
        &app,
        "PUT",
        "/api/money/settings",
        Some(&ana),
        Some(s.clone()),
    )
    .await;
    assert!(
        !alerts(&app, &ana, "2026-12-10")
            .await
            .iter()
            .any(|a| a["kind"] == "large_transaction")
    );
    s["large_minor"] = json!(0);
    let r = send(&app, "PUT", "/api/money/settings", Some(&ana), Some(s)).await;
    assert_eq!(r.status, 400);

    // November in review.
    let r = send(
        &app,
        "GET",
        "/api/money/review?month=2026-11",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["month"], "2026-11-01");
    assert_eq!(r.json["spent_minor"], 30_000 + 1_290 + 1_890);
    assert_eq!(r.json["previous_minor"], 30_000 + 1_290 + 1_590);
    assert_eq!(r.json["categories"][0]["category_id"], groceries.as_str());
    assert_eq!(r.json["categories"][0]["previous_minor"], 30_000);
    assert_eq!(r.json["largest"][0]["label"], "Aldi");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn alerts_and_the_review_go_to_the_chat_once(db: PgPool) {
    let sent: Sent = Default::default();
    let tg = fake_telegram(sent.clone()).await;
    let (app, state) = test_app_with_state(db.clone(), &[("HOMY_TELEGRAM_API", &tg)]);
    let t = owner(&app).await;
    let r = send(
        &app,
        "PUT",
        "/api/channels/telegram",
        Some(&t),
        Some(json!({"token": "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZ"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let me = send(&app, "GET", "/api/me", Some(&t), None).await.json;
    let hid: Uuid = me["current_household_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let uid: Uuid = me["user"]["id"].as_str().unwrap().parse().unwrap();
    sqlx::query(
        "INSERT INTO channel_links (id, household_id, user_id, channel, external_id, lang, tz)
         VALUES ($1, $2, $3, 'telegram', '42', 'en', 'Europe/Zurich')",
    )
    .bind(Uuid::now_v7())
    .bind(hid)
    .bind(uid)
    .execute(&db)
    .await
    .unwrap();
    let acc = account(&app, &t, json!({"name": "Compte", "space": "family"})).await;
    let groceries = cat(&app, &t, "groceries").await;
    tx(
        &app,
        &t,
        &acc,
        "2026-12-15",
        -50_000,
        "Coop",
        Some(&groceries),
    )
    .await;
    tx(&app, &t, &acc, "2027-01-01", -150_000, "Apple Store", None).await;

    // 2 January, 10:00 in Zurich: the new alert, and December in review.
    let now = Utc.with_ymd_and_hms(2027, 1, 2, 9, 0, 0).unwrap();
    let apis = &state.config.channels;
    assert_eq!(insights::run_notices(&db, apis, now).await.unwrap(), 2);
    let texts: Vec<String> = sent
        .lock()
        .unwrap()
        .iter()
        .map(|m| m["text"].as_str().unwrap_or_default().to_string())
        .collect();
    assert!(
        texts
            .iter()
            .any(|t| t.contains("Large payment: Apple Store")),
        "{texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("December in review")),
        "{texts:?}"
    );
    // Each once.
    assert_eq!(insights::run_notices(&db, apis, now).await.unwrap(), 0);

    // Nothing to the chat when the member doesn't want it.
    sent.lock().unwrap().clear();
    let mut s = send(&app, "GET", "/api/money/settings", Some(&t), None)
        .await
        .json;
    s["push_alerts"] = json!(false);
    send(&app, "PUT", "/api/money/settings", Some(&t), Some(s)).await;
    tx(
        &app,
        &t,
        &acc,
        "2027-01-02",
        -120_000,
        "Interdiscount",
        None,
    )
    .await;
    assert_eq!(insights::run_notices(&db, apis, now).await.unwrap(), 0);
    assert!(sent.lock().unwrap().is_empty());
}
