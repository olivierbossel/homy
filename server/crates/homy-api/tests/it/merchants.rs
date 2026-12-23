//! Companies: payees are linked to one merchant whatever their wording, bills are settled by the
//! payments that match them, and documents are tagged with their company's category.

use crate::common;
use axum::{Router, body::Body, http::Request, routing::post};
use common::*;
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

async fn account(app: &Router, t: &str, name: &str, space: &str) -> String {
    let r = send(
        app,
        "POST",
        "/api/accounts",
        Some(t),
        Some(json!({"name": name, "kind": "checking", "space": space})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["id"].as_str().unwrap().to_string()
}

async fn spend(app: &Router, t: &str, acc: &str, day: &str, amount: i64, text: &str) -> Value {
    let r = send(
        app,
        "POST",
        "/api/transactions",
        Some(t),
        Some(json!({
            "account_id": acc, "booked_on": day, "amount_minor": amount, "description": text
        })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json
}

async fn merchants(app: &Router, t: &str) -> Vec<Value> {
    let r = send(app, "GET", "/api/merchants", Some(t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json.as_array().unwrap().clone()
}

fn named<'a>(list: &'a [Value], name: &str) -> Option<&'a Value> {
    list.iter().find(|m| m["name"] == name)
}

async fn bill(app: &Router, t: &str, body: Value) -> String {
    let r = send(app, "POST", "/api/invoices", Some(t), Some(body)).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["id"].as_str().unwrap().to_string()
}

async fn get_bill(app: &Router, t: &str, id: &str) -> Value {
    send(app, "GET", &format!("/api/invoices/{id}"), Some(t), None)
        .await
        .json
}

async fn category(app: &Router, t: &str, name: &str) -> String {
    let r = send(app, "GET", "/api/categories", Some(t), None).await;
    r.json
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == name)
        .unwrap_or_else(|| panic!("no category {name}: {:?}", r.json))["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn payees_become_companies(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let acc = account(&app, &t, "Compte", "family").await;

    let a = spend(&app, &t, &acc, "2026-12-02", -4520, "MIGROS LAUSANNE 1234").await;
    let b = spend(&app, &t, &acc, "2026-12-09", -1890, "Migros").await;
    spend(&app, &t, &acc, "2026-12-10", -6990, "Kiosk du Pont").await;
    assert_eq!(a["merchant_id"], b["merchant_id"], "one company for both");
    // A well-known company comes with its category.
    assert_eq!(a["categorized_by"], "merchant");
    assert_eq!(a["category_id"], category(&app, &t, "Groceries").await);

    let list = merchants(&app, &t).await;
    let migros = named(&list, "MIGROS LAUSANNE 1234")
        .or_else(|| named(&list, "Migros Lausanne"))
        .unwrap_or_else(|| panic!("{list:?}"));
    assert_eq!(migros["transactions"], 2);
    let kiosk = list
        .iter()
        .find(|m| m["name"].as_str().unwrap().contains("Kiosk"))
        .unwrap();
    assert!(kiosk["category_id"].is_null());

    // A category set on a company goes to its transactions.
    let leisure = category(&app, &t, "Leisure").await;
    let kid = kiosk["id"].as_str().unwrap();
    let r = send(
        &app,
        "PATCH",
        &format!("/api/merchants/{kid}"),
        Some(&t),
        Some(json!({"category_id": leisure, "name": "Kiosk"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["name"], "Kiosk");
    let d = send(
        &app,
        "GET",
        &format!("/api/merchants/{kid}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(d.status, 200, "{:?}", d.json);
    assert_eq!(d.json["transactions"][0]["category_id"], leisure);
    assert_eq!(d.json["months"].as_array().unwrap().len(), 12);

    // Merge: everything moves, and the old wording is found under the one that stays.
    let mid = migros["id"].as_str().unwrap();
    let r = send(
        &app,
        "POST",
        &format!("/api/merchants/{kid}/merge"),
        Some(&t),
        Some(json!({"into": mid})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["transactions"], 3);
    let again = spend(&app, &t, &acc, "2026-12-11", -500, "KIOSK DU PONT").await;
    assert_eq!(again["merchant_id"], mid);
    let gone = send(
        &app,
        "GET",
        &format!("/api/merchants/{kid}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(gone.status, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn payments_settle_bills(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let acc = account(&app, &t, "Compte", "family").await;

    // Same company and amount, a few days before it is due.
    let assura = bill(
        &app,
        &t,
        json!({"payee": "Assura-Basis SA", "amount_minor": 35000, "due_date": "2026-12-20"}),
    )
    .await;
    let other = bill(
        &app,
        &t,
        json!({"payee": "Assura-Basis SA", "amount_minor": 35000, "due_date": "2027-03-20"}),
    )
    .await;
    let tx = spend(
        &app,
        &t,
        &acc,
        "2026-12-17",
        -35000,
        "ASSURA BASIS AG PRIMES",
    )
    .await;
    let b = get_bill(&app, &t, &assura).await;
    assert_eq!(b["status"], "paid", "{b:?}");
    assert_eq!(b["paid_by"], "auto");
    assert_eq!(b["paid_on"], "2026-12-17");
    assert_eq!(b["paid_transaction_id"], tx["id"]);
    assert_eq!(b["merchant_id"], tx["merchant_id"]);
    // One payment settles one bill, and not one due months later.
    assert_eq!(get_bill(&app, &t, &other).await["status"], "open");

    // Undone, it stays open even when Homy looks again.
    let r = send(
        &app,
        "POST",
        &format!("/api/invoices/{assura}/reopen"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    spend(&app, &t, &acc, "2026-12-18", -100, "Kiosk").await;
    let b = get_bill(&app, &t, &assura).await;
    assert_eq!(b["status"], "open");
    assert!(b["paid_transaction_id"].is_null());

    // A QR reference in the bank line settles a bill whatever the payee says.
    let qr = bill(
        &app,
        &t,
        json!({"payee": "Commune de Pully", "amount_minor": 12000, "due_date": "2026-12-31",
               "reference": "21 00000 00003 13947 14300 09017"}),
    )
    .await;
    spend(
        &app,
        &t,
        &acc,
        "2026-12-21",
        -12000,
        "E-BANKING ORDER REF 210000000003139471430009017",
    )
    .await;
    assert_eq!(get_bill(&app, &t, &qr).await["paid_by"], "auto");

    // Paid by hand: the member did it.
    let hand = bill(
        &app,
        &t,
        json!({"payee": "Garage Central", "amount_minor": 8000, "due_date": "2026-12-31"}),
    )
    .await;
    let r = send(
        &app,
        "POST",
        &format!("/api/invoices/{hand}/pay"),
        Some(&t),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["paid_by"], "member");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn companies_follow_what_the_member_sees(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let lea = member(&app, &t, "lea@example.com").await;
    let mine = account(&app, &lea, "Privé", "mine").await;
    spend(&app, &lea, &mine, "2026-12-05", -15000, "Cabinet Dr Martin").await;

    let hers = merchants(&app, &lea).await;
    let m = hers
        .iter()
        .find(|m| m["name"].as_str().unwrap().contains("Martin"))
        .unwrap_or_else(|| panic!("{hers:?}"));
    let id = m["id"].as_str().unwrap();
    // Not to the owner: only a private account names that company.
    assert!(merchants(&app, &t).await.is_empty());
    let r = send(&app, "GET", &format!("/api/merchants/{id}"), Some(&t), None).await;
    assert_eq!(r.status, 404);

    // Money off: no companies.
    let me = send(&app, "GET", "/api/me", Some(&t), None).await.json;
    let on: Vec<Value> = me["households"][0]["apps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| *a != "money")
        .cloned()
        .collect();
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&t),
        Some(json!({ "enabled": on })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(&app, "GET", "/api/merchants", Some(&lea), None).await;
    assert_eq!(r.status, 404);
}

/// A fake Ollama that reads every file as `extraction`.
async fn fake_ollama(extraction: Value) -> String {
    let content = extraction.to_string();
    let app = Router::new()
        .route(
            "/api/chat",
            post(move || {
                let content = content.clone();
                async move {
                    axum::Json(json!({ "message": { "content": content }, "done_reason": "stop" }))
                }
            }),
        )
        .route(
            "/api/embed",
            post(|| async { axum::Json(json!({ "embeddings": [[0.1, 0.2, 0.3]] })) }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn documents_get_their_company_and_its_category(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let x = json!({
        "kind": "invoice", "title": "Assura – primes 2027", "issuer": "Assura-Basis SA",
        "date": "2026-12-02", "tags": [], "summary": "", "text": "", "confidence": 0.9,
        "people": [], "folder": "", "category": "",
        "money": { "payee": "", "amount": 0, "currency": "", "due_date": "", "reference": "", "iban": "" },
        "recurring": { "name": "", "amount": 0, "currency": "", "interval": "", "start_date": "", "notice_days": 0, "end_date": "" },
        "appointment": { "title": "", "date": "", "time": "", "location": "" }
    });
    use_ollama(&app, &t, &fake_ollama(x).await).await;
    let b = "homyboundary";
    let body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\nfamily\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"assura.txt\"\r\nContent-Type: text/plain\r\n\r\n\
         Assura primes 2027: a page of text long enough to be read and classified.\r\n--{b}--\r\n"
    );
    let req = Request::post("/api/documents")
        .header("authorization", format!("Bearer {t}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(&app, req).await;
    assert_eq!(status, 201, "{}", String::from_utf8_lossy(&bytes));
    let doc: Value = serde_json::from_slice(&bytes).unwrap();
    let id = doc["id"].as_str().unwrap();
    drain(&state, 100).await;

    let d = send(&app, "GET", &format!("/api/documents/{id}"), Some(&t), None).await;
    let tags: Vec<String> = d.json["tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap().to_lowercase())
        .collect();
    assert!(tags.iter().any(|t| t == "insurance"), "{tags:?}");

    let list = merchants(&app, &t).await;
    let assura = named(&list, "Assura-Basis SA").unwrap_or_else(|| panic!("{list:?}"));
    let m = assura["id"].as_str().unwrap();
    let detail = send(&app, "GET", &format!("/api/merchants/{m}"), Some(&t), None).await;
    assert_eq!(detail.json["documents"][0]["id"], id, "{:?}", detail.json);
}
