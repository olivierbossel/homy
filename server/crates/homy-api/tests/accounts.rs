mod common;
use axum::{Router, body::Body, http::Request, routing::post};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn import(
    app: &Router,
    token: &str,
    account: &str,
    name: &str,
    content: &str,
) -> (u16, Value) {
    let b = "homyboundary";
    let body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: text/plain\r\n\r\n{content}\r\n--{b}--\r\n"
    );
    let req = Request::post(format!("/api/accounts/{account}/import"))
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn account(app: &Router, t: &str, name: &str, kind: &str, opening: i64) -> String {
    let r = send(
        app,
        "POST",
        "/api/accounts",
        Some(t),
        Some(json!({
            "name": name, "kind": kind, "opening_balance_minor": opening
        })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["id"].as_str().unwrap().to_string()
}

async fn category_id(app: &Router, t: &str, key: &str) -> String {
    let c = send(app, "GET", "/api/categories", Some(t), None).await;
    c.json
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["key"] == key)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string()
}

const SWISS_CSV: &str = "Konto;CH93 0076 2011 6238 5295 7\n\
Datum;Buchungstext;Belastung;Gutschrift\n\
03.12.2026;Kartenzahlung MIGROS LAUSANNE 02.12.2026;45.10;\n\
04.12.2026;Kartenzahlung MIGROS PULLY 03.12.2026;18.20;\n\
05.12.2026;Kartenzahlung Café du Lac;4.50;\n\
05.12.2026;Kartenzahlung Café du Lac;4.50;\n\
25.11.2026;Lohn ACME SA;;6'500.00\n\
01.12.2026;Übertrag Sparkonto;500.00;\n";

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn import_dedupe_balance_rules_transfers(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let checking = account(&app, &t, "Compte privé", "checking", 100000).await;
    let savings = account(&app, &t, "Épargne", "savings", 0).await;

    let (s, r) = import(&app, &t, &checking, "export.csv", SWISS_CSV).await;
    assert_eq!(s, 200, "{r:?}");
    assert_eq!(r["format"], "csv");
    assert_eq!(r["imported"], 6, "identical coffees both count");
    assert_eq!(r["duplicates"], 0);

    // Re-import: everything is a duplicate.
    let (_, again) = import(&app, &t, &checking, "export.csv", SWISS_CSV).await;
    assert_eq!(again["imported"], 0);
    assert_eq!(again["duplicates"], 6);

    let acc = send(
        &app,
        "GET",
        &format!("/api/accounts/{checking}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(
        acc.json["balance_minor"],
        100000 - 4510 - 1820 - 450 - 450 + 650000 - 50000
    );
    assert_eq!(acc.json["transaction_count"], 6);

    // The savings side arrives a day later as OFX: it pairs as a transfer.
    let ofx = "OFXHEADER:100\n<OFX><BANKTRANLIST><STMTTRN><DTPOSTED>20261202<TRNAMT>500.00<FITID>S1<NAME>Virement compte privé</STMTTRN></BANKTRANLIST></OFX>";
    let (_, r) = import(&app, &t, &savings, "savings.ofx", ofx).await;
    assert_eq!(r["format"], "ofx");
    assert_eq!(r["transfers"], 2);
    let transfer = category_id(&app, &t, "transfer").await;
    let list = send(
        &app,
        "GET",
        &format!("/api/transactions?category_id={transfer}"),
        Some(&t),
        None,
    )
    .await;
    let items = list.json["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["transfer_id"], items[1]["transfer_id"]);

    // Remember a correction: other Migros purchases follow.
    let groceries = category_id(&app, &t, "groceries").await;
    let migros = send(&app, "GET", "/api/transactions?q=migros", Some(&t), None).await;
    let items = migros.json["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    let pully = items.iter().find(|i| i["payee"] == "Migros Pully").unwrap();
    let laus = items
        .iter()
        .find(|i| i["payee"] == "Migros Lausanne")
        .unwrap();
    let u = send(
        &app,
        "PATCH",
        &format!("/api/transactions/{}", pully["id"].as_str().unwrap()),
        Some(&t),
        Some(json!({"category_id": groceries, "remember": true, "payee": "Migros"})),
    )
    .await;
    assert_eq!(u.status, 200, "{:?}", u.json);
    assert_eq!(u.json["categorized_by"], "user");
    let other = send(
        &app,
        "GET",
        &format!("/api/transactions/{}", laus["id"].as_str().unwrap()),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(other.json["category_id"], groceries.as_str());
    assert_eq!(other.json["categorized_by"], "rule");
    let rules = send(&app, "GET", "/api/category-rules", Some(&t), None).await;
    assert_eq!(rules.json[0]["pattern"], "migros");

    // New imports use the rule straight away.
    let more = "Date,Description,Amount\n2026-12-10,MIGROS GENEVE,-30.00\n";
    let (_, r) = import(&app, &t, &checking, "more.csv", more).await;
    assert_eq!(r["categorized"], 1);
    assert_eq!(r["ai_queued"], false);

    // Moving a transfer to another category unpairs both sides.
    let leisure = category_id(&app, &t, "leisure").await;
    let tr = send(
        &app,
        "GET",
        &format!("/api/transactions?category_id={transfer}"),
        Some(&t),
        None,
    )
    .await;
    let id = tr.json["items"][0]["id"].as_str().unwrap();
    send(
        &app,
        "PATCH",
        &format!("/api/transactions/{id}"),
        Some(&t),
        Some(json!({"category_id": leisure})),
    )
    .await;
    let tr = send(
        &app,
        "GET",
        &format!("/api/transactions?category_id={transfer}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(tr.json["items"][0]["transfer_id"], Value::Null);

    // Garbage is rejected clearly.
    let (s, r) = import(&app, &t, &checking, "x.csv", "hello,world\n1,2\n").await;
    assert_eq!(s, 400, "{r:?}");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn ai_categorizes_the_rest(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    // Fake Ollama: answers with categories for lines 1 and 2, unsure for line 3.
    let answer = json!({"items": [
        {"id": "1", "category": "Eating out", "payee": "Café du Lac"},
        {"id": "2", "category": "Salary", "payee": "ACME SA"},
        {"id": "3", "category": "", "payee": ""},
        {"id": "99", "category": "Groceries", "payee": "nope"}
    ]})
    .to_string();
    let fake =
        Router::new().route(
            "/api/chat",
            post(move || {
                let content = answer.clone();
                async move {
                    axum::Json(json!({"message": {"content": content}, "done_reason": "stop"}))
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, fake).await.unwrap() });
    let r = send(
        &app,
        "PUT",
        "/api/ai/settings",
        Some(&t),
        Some(json!({"provider": "ollama", "ollama_url": url, "model": "test"})),
    )
    .await;
    assert_eq!(r.status, 200);

    let checking = account(&app, &t, "Compte", "checking", 0).await;
    let csv = "Date;Text;Amount\n2026-12-05;CAFE DU LAC 1234;-4.50\n2026-11-25;ACME SA SALAIRE;6500.00\n2026-11-20;XYZ 0000;-10.00\n";
    let (_, r) = import(&app, &t, &checking, "a.csv", csv).await;
    assert_eq!(r["imported"], 3);
    assert_eq!(r["ai_queued"], true);

    let worker = homy_api::worker::worker(&state);
    assert!(worker.run_once().await.unwrap());

    let list = send(&app, "GET", "/api/transactions", Some(&t), None).await;
    let items = list.json["items"].as_array().unwrap();
    let cafe = items
        .iter()
        .find(|i| i["description"].as_str().unwrap().starts_with("CAFE"))
        .unwrap();
    assert_eq!(cafe["categorized_by"], "ai");
    assert_eq!(cafe["payee"], "Café du Lac");
    assert_eq!(list.json["uncategorized"], 1);

    // Subscriptions can be detected from transactions too.
    for d in ["2026-09-03", "2026-10-03", "2026-11-03"] {
        send(&app, "POST", "/api/transactions", Some(&t), Some(json!({
            "account_id": checking, "booked_on": d, "amount_minor": -2290, "description": "NETFLIX.COM"
        }))).await;
    }
    let s = send(
        &app,
        "GET",
        "/api/subscriptions/suggestions?today=2026-12-22",
        Some(&t),
        None,
    )
    .await;
    let sug = s.json.as_array().unwrap();
    assert!(
        sug.iter().any(|x| x["name"] == "Netflix.com"
            && x["amount_minor"] == 2290
            && x["interval"] == "month"),
        "{sug:?}"
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn categories_crud_and_scope(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let t = owner(&app).await;
    let list = send(&app, "GET", "/api/categories", Some(&t), None).await;
    assert!(list.json.as_array().unwrap().len() >= 20);
    let c = send(
        &app,
        "POST",
        "/api/categories",
        Some(&t),
        Some(json!({"name": "Pets"})),
    )
    .await;
    assert_eq!(c.status, 201);
    let dup = send(
        &app,
        "POST",
        "/api/categories",
        Some(&t),
        Some(json!({"name": "pets"})),
    )
    .await;
    assert_eq!(dup.status, 409);
    let groceries = category_id(&app, &t, "groceries").await;
    let r = send(
        &app,
        "PATCH",
        &format!("/api/categories/{groceries}"),
        Some(&t),
        Some(json!({"name": "Courses"})),
    )
    .await;
    assert_eq!(
        r.json["key"],
        Value::Null,
        "renaming drops the translation key"
    );

    let acc = account(&app, &t, "Compte", "checking", 0).await;
    let other = register(&app, "other@example.com", None).await;
    let o = other.json["token"].as_str().unwrap();
    assert_eq!(
        send(&app, "GET", &format!("/api/accounts/{acc}"), Some(o), None)
            .await
            .status,
        404
    );
    let (s, _) = import(&app, o, &acc, "x.csv", SWISS_CSV).await;
    assert_eq!(s, 404);
    let x = send(
        &app,
        "POST",
        "/api/transactions",
        Some(o),
        Some(json!({
            "account_id": acc, "booked_on": "2026-12-01", "amount_minor": -100, "description": "x"
        })),
    )
    .await;
    assert_eq!(x.status, 404);
}
