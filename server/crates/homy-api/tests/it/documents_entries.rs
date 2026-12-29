use crate::common;
use axum::{Router, body::Body, http::Request, routing::post};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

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

fn reading(kind: &str, confidence: f64) -> Value {
    json!({
        "kind": kind, "title": "Swisscom – décembre 2026", "issuer": "Swisscom", "date": "2026-12-02",
        "tags": [], "summary": "", "text": "", "confidence": confidence, "people": [], "folder": "",
        "money": { "payee": "", "amount": 0, "currency": "", "due_date": "", "reference": "", "iban": "" },
        "category": "",
        "recurring": { "name": "", "amount": 0, "currency": "", "interval": "", "start_date": "", "notice_days": 0, "end_date": "" },
        "appointment": { "title": "", "date": "", "time": "", "location": "" }
    })
}

/// Upload a text file read as `x` by a fresh fake AI, and wait until it is read.
async fn read_as(
    app: &Router,
    state: &homy_api::state::AppState,
    t: &str,
    name: &str,
    x: Value,
) -> String {
    use_ollama(app, t, &fake_ollama(x).await).await;
    let b = "homyboundary";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\nfamily\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: text/plain\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(
        format!("{name}: a page of text long enough to be read and classified.").as_bytes(),
    );
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post("/api/documents")
        .header("authorization", format!("Bearer {t}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    assert_eq!(status, 201, "{}", String::from_utf8_lossy(&bytes));
    let doc: Value = serde_json::from_slice(&bytes).unwrap();
    drain(state, 100).await;
    doc["id"].as_str().unwrap().to_string()
}

async fn entries(app: &Router, t: &str, doc: &str) -> Value {
    let r = send(
        app,
        "GET",
        &format!("/api/documents/{doc}/entries"),
        Some(t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json
}

async fn set_auto(app: &Router, t: &str, auto: &str) {
    let mut s = send(app, "GET", "/api/documents/settings", Some(t), None)
        .await
        .json;
    s["entries"]["auto"] = json!(auto);
    let r = send(app, "PUT", "/api/documents/settings", Some(t), Some(s)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

/// The document suggestions that wait in a member's Inbox.
async fn in_inbox(app: &Router, t: &str) -> Vec<Value> {
    let r = send(app, "GET", "/api/inbox/feed", Some(t), None).await;
    let all = r.json["entries"].as_array().unwrap().clone();
    all.into_iter()
        .map(|e| e["thing"].clone())
        .filter(|t| t["kind"] == "document_entry")
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn what_a_new_document_could_give_waits_in_the_inbox_of_who_added_it(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let invite = Some(json!({"role": "member"}));
    let uri = "/api/households/current/invites";
    let inv = send(&app, "POST", uri, Some(&t), invite).await;
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str()).await;
    let ana = ana.json["token"].as_str().unwrap().to_string();
    let mut x = reading("letter", 0.9);
    x["appointment"] =
        json!({ "title": "Dentist", "date": "2027-01-12", "time": "14:30", "location": "" });
    let doc = read_as(&app, &state, &t, "letter.txt", x).await;

    let found = in_inbox(&app, &t).await;
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["suggestion"]["document_id"], doc.as_str());
    assert_eq!(found[0]["suggestion"]["entry"]["title"], "Dentist");
    // Ana sees the document, not what waits for someone else.
    assert!(in_inbox(&app, &ana).await.is_empty());

    // A document read before this, or an old one read again, brings nothing.
    let told = "UPDATE documents SET suggested_at = NULL, created_at = now() - interval '30 days'";
    sqlx::query(told).execute(&db).await.unwrap();
    let id: uuid::Uuid = doc.parse().unwrap();
    let home: uuid::Uuid = sqlx::query_scalar("SELECT household_id FROM documents")
        .fetch_one(&db)
        .await
        .unwrap();
    homy_core::documents::entries::tell(&db, home, id)
        .await
        .unwrap();
    assert!(in_inbox(&app, &t).await.is_empty());
    sqlx::query("UPDATE documents SET created_at = now()")
        .execute(&db)
        .await
        .unwrap();
    homy_core::documents::entries::tell(&db, home, id)
        .await
        .unwrap();
    assert_eq!(in_inbox(&app, &t).await.len(), 1);

    let uri = format!("/api/documents/{doc}/entries/event/dismiss?key=event:0");
    assert!(send(&app, "POST", &uri, Some(&t), None).await.status < 300);
    assert!(in_inbox(&app, &t).await.is_empty());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_invoice_suggests_a_bill_and_a_sure_one_makes_it(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let mut x = reading("invoice", 0.95);
    x["money"] = json!({ "payee": "Swisscom", "amount": 84.5, "currency": "CHF", "due_date": "2026-12-31",
        "reference": "21 00000 00003 13947 14300 09017", "iban": "CH44 3199 9123 0008 8901 2" });

    // By default only exact (QR-bill) data makes a bill on its own: this one is suggested.
    let doc = read_as(&app, &state, &t, "facture.txt", x.clone()).await;
    let e = entries(&app, &t, &doc).await;
    assert_eq!(e["links"], json!([]));
    let s = &e["suggestions"][0];
    assert_eq!(s["target"], "bill");
    assert_eq!(
        (s["payee"].as_str(), s["amount_minor"].as_i64()),
        (Some("Swisscom"), Some(8450))
    );
    assert_eq!(s["due_date"], "2026-12-31");
    assert_eq!(s["exact"], false);
    let r = send(
        &app,
        "POST",
        &format!("/api/documents/{doc}/entries"),
        Some(&t),
        Some(s.clone()),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["target"], "bill");
    let bill = r.json["id"].as_str().unwrap().to_string();
    let inv = send(
        &app,
        "GET",
        &format!("/api/invoices/{bill}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(inv.json["document_id"], doc.as_str());
    let e = entries(&app, &t, &doc).await;
    assert_eq!(e["suggestions"], json!([]));
    assert_eq!(e["links"][0]["title"], "Swisscom");
    let src = send(
        &app,
        "GET",
        &format!("/api/documents/sources/bill/{bill}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(src.json["id"], doc.as_str());

    // When the household lets sure readings make entries, the next one is a bill on its own.
    set_auto(&app, &t, "confident").await;
    let doc = read_as(&app, &state, &t, "facture-2.txt", x).await;
    let e = entries(&app, &t, &doc).await;
    assert_eq!(e["links"][0]["target"], "bill", "{e:?}");
    assert_eq!(e["suggestions"], json!([]));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_receipt_goes_with_its_bank_transaction(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let acc = send(
        &app,
        "POST",
        "/api/accounts",
        Some(&t),
        Some(json!({ "name": "Compte courant", "kind": "checking", "opening_balance_minor": 0 })),
    )
    .await;
    let acc = acc.json["id"].as_str().unwrap().to_string();
    let tx = send(&app, "POST", "/api/transactions", Some(&t), Some(json!({
        "account_id": acc, "booked_on": "2026-12-03", "amount_minor": -5420, "description": "MIGROS LAUSANNE"
    }))).await;
    assert_eq!(tx.status, 201, "{:?}", tx.json);
    let tx = tx.json["id"].as_str().unwrap().to_string();

    let mut x = reading("receipt", 0.8);
    x["issuer"] = json!("Migros");
    x["money"]["amount"] = json!(54.2);
    x["money"]["currency"] = json!("CHF");
    x["category"] = json!("groceries");
    let doc = read_as(&app, &state, &t, "ticket.txt", x.clone()).await;
    let s = entries(&app, &t, &doc).await["suggestions"][0].clone();
    assert_eq!(s["target"], "expense");
    assert_eq!(s["transaction_id"], tx.as_str());
    assert_eq!(s["matched"]["account"], "Compte courant");
    assert_eq!(s["account_id"], acc.as_str());
    assert!(s["category_id"].is_string(), "{s:?}");
    let r = send(
        &app,
        "POST",
        &format!("/api/documents/{doc}/entries"),
        Some(&t),
        Some(s),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["id"], tx.as_str());
    let src = send(
        &app,
        "GET",
        &format!("/api/documents/sources/expense/{tx}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(src.json["id"], doc.as_str());

    // Another receipt of the same amount finds no free transaction: it proposes a new expense.
    let doc2 = read_as(&app, &state, &t, "ticket-2.txt", x).await;
    let s = entries(&app, &t, &doc2).await["suggestions"][0].clone();
    assert_eq!(s["transaction_id"], Value::Null);
    // Attaching it to the transaction the first receipt has is refused.
    let mut taken = s.clone();
    taken["transaction_id"] = json!(tx);
    let r = send(
        &app,
        "POST",
        &format!("/api/documents/{doc2}/entries"),
        Some(&t),
        Some(taken),
    )
    .await;
    assert_eq!(r.status, 409);
    let r = send(
        &app,
        "POST",
        &format!("/api/documents/{doc2}/entries"),
        Some(&t),
        Some(s),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let list = send(&app, "GET", "/api/transactions", Some(&t), None).await;
    let new = list.json["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == r.json["id"])
        .unwrap()
        .clone();
    assert_eq!(new["amount_minor"], -5420);
    assert_eq!(new["booked_on"], "2026-12-02");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_contract_suggests_a_subscription_unless_dismissed_or_off(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let mut x = reading("contract", 0.8);
    x["recurring"] = json!({ "name": "Swisscom inOne", "amount": 59.9, "currency": "CHF", "interval": "month",
        "start_date": "2027-01-01", "notice_days": 60, "end_date": "" });
    let doc = read_as(&app, &state, &t, "contrat.txt", x.clone()).await;
    let s = entries(&app, &t, &doc).await["suggestions"][0].clone();
    assert_eq!(s["target"], "subscription");
    assert_eq!(
        (s["name"].as_str(), s["amount_minor"].as_i64()),
        (Some("Swisscom inOne"), Some(5990))
    );
    assert_eq!(s["notice_days"], 60);

    let r = send(
        &app,
        "POST",
        &format!("/api/documents/{doc}/entries/subscription/dismiss"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    assert_eq!(entries(&app, &t, &doc).await["suggestions"], json!([]));

    // Created by hand, then unlinked: the subscription stays.
    let r = send(
        &app,
        "POST",
        &format!("/api/documents/{doc}/entries"),
        Some(&t),
        Some(s.clone()),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let sub = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "DELETE",
        &format!("/api/documents/{doc}/entries/subscription/{sub}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    assert_eq!(entries(&app, &t, &doc).await["links"], json!([]));
    let r = send(
        &app,
        "GET",
        &format!("/api/subscriptions/{sub}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200);

    // With Money off there is nothing to suggest, and creating is refused.
    let doc2 = read_as(&app, &state, &t, "contrat-2.txt", x).await;
    let apps = send(&app, "GET", "/api/me", Some(&t), None).await.json;
    let on: Vec<Value> = apps["households"][0]["apps"]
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
    assert_eq!(entries(&app, &t, &doc2).await["suggestions"], json!([]));
    let r = send(
        &app,
        "POST",
        &format!("/api/documents/{doc2}/entries"),
        Some(&t),
        Some(s),
    )
    .await;
    assert_eq!(r.status, 409);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_letter_suggests_an_appointment_in_the_members_time_zone(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let mut x = reading("medical", 0.99);
    x["appointment"] = json!({ "title": "Dentiste – Dr Rossi", "date": "2027-01-12", "time": "14:30", "location": "Rue du Marché 4" });
    set_auto(&app, &t, "confident").await;
    let doc = read_as(&app, &state, &t, "rdv.txt", x).await;
    // Even a sure appointment is only suggested: the letter's time has no time zone.
    let e = entries(&app, &t, &doc).await;
    assert_eq!(e["links"], json!([]));
    let mut s = e["suggestions"][0].clone();
    assert_eq!(s["target"], "event");
    assert_eq!(s["time"], "14:30");
    s["tz"] = json!("Europe/Zurich");
    let r = send(
        &app,
        "POST",
        &format!("/api/documents/{doc}/entries"),
        Some(&t),
        Some(s),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let ev = send(
        &app,
        "GET",
        &format!("/api/events/{}", r.json["id"].as_str().unwrap()),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(
        ev.json["starts_at"], "2027-01-12T13:30:00Z",
        "{:?}",
        ev.json
    );
    assert_eq!(ev.json["location"], "Rue du Marché 4");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn entries_of_a_private_document_are_its_members(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str()).await;
    let ana = ana.json["token"].as_str().unwrap().to_string();
    let doc = read_as(&app, &state, &t, "x.txt", reading("letter", 0.5)).await;
    let r = send(
        &app,
        "PATCH",
        &format!("/api/documents/{doc}"),
        Some(&t),
        Some(json!({"space": "mine"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(
        &app,
        "GET",
        &format!("/api/documents/{doc}/entries"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
}

/// Call an assistant tool over MCP, as an agent of the member in Zurich.
async fn tool(app: &Router, agent: &str, name: &str, args: Value) -> (bool, Value) {
    let r = send(
        app,
        "POST",
        "/mcp?tz=Europe/Zurich",
        Some(agent),
        Some(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": {"name": name, "arguments": args}})),
    )
    .await;
    let res = &r.json["result"];
    let text = res["content"][0]["text"].as_str().unwrap_or_default();
    (
        res["isError"] == true,
        serde_json::from_str(text).unwrap_or(json!(text)),
    )
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_assistant_adds_and_dismisses_entries(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let tok = send(
        &app,
        "POST",
        "/api/tokens",
        Some(&t),
        Some(json!({"name": "agent"})),
    )
    .await;
    let agent = tok.json["secret"].as_str().unwrap().to_string();
    let mut x = reading("invoice", 0.8);
    x["money"] = json!({ "payee": "Swisscom", "amount": 84.5, "currency": "CHF", "due_date": "2026-12-31",
        "reference": "", "iban": "" });
    x["appointment"] = json!({ "title": "Rendez-vous technicien", "date": "2027-01-08", "time": "09:00", "location": "" });
    let doc = read_as(&app, &state, &t, "facture.txt", x).await;

    let (err, v) = tool(&app, &agent, "document_entries", json!({"id": doc})).await;
    assert!(!err, "{v}");
    let targets: Vec<&str> = v["suggestions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["target"].as_str().unwrap())
        .collect();
    assert_eq!(targets, ["bill", "event"]);

    // The member corrected the amount; the rest comes from the suggestion.
    let (err, v) = tool(
        &app,
        &agent,
        "add_document_entry",
        json!({"id": doc, "target": "bill", "amount": 89.9}),
    )
    .await;
    assert!(!err, "{v}");
    assert_eq!(v["created"]["target"], "bill");
    assert_eq!(v["created"]["amount_minor"], 8990);
    let bill = v["created"]["id"].as_str().unwrap();
    let inv = send(
        &app,
        "GET",
        &format!("/api/invoices/{bill}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(
        (inv.json["payee"].as_str(), inv.json["due_date"].as_str()),
        (Some("Swisscom"), Some("2026-12-31"))
    );

    // Adding it twice: nothing left to add.
    let (err, v) = tool(
        &app,
        &agent,
        "add_document_entry",
        json!({"id": doc, "target": "bill"}),
    )
    .await;
    assert!(err, "{v}");

    // The appointment at 09:00 is the member's time, in Zurich.
    let (err, v) = tool(
        &app,
        &agent,
        "add_document_entry",
        json!({"id": doc, "target": "event"}),
    )
    .await;
    assert!(!err, "{v}");
    let ev = send(
        &app,
        "GET",
        &format!("/api/events/{}", v["created"]["id"].as_str().unwrap()),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(ev.json["starts_at"], "2027-01-08T08:00:00Z");

    let (err, v) = tool(&app, &agent, "document_entries", json!({"id": doc})).await;
    assert!(!err, "{v}");
    assert_eq!(v["links"].as_array().unwrap().len(), 2);
    assert_eq!(v["suggestions"], json!([]));

    // The member doesn't want the next invoice's bill: it isn't suggested again.
    let mut x2 = reading("invoice", 0.8);
    x2["money"] = json!({ "payee": "Romande Energie", "amount": 120.0, "currency": "CHF",
        "due_date": "", "reference": "", "iban": "" });
    let doc2 = read_as(&app, &state, &t, "facture-2.txt", x2).await;
    assert_eq!(
        entries(&app, &t, &doc2).await["suggestions"][0]["target"],
        "bill"
    );
    let (err, v) = tool(
        &app,
        &agent,
        "dismiss_document_entry",
        json!({"id": doc2, "target": "bill"}),
    )
    .await;
    assert!(!err, "{v}");
    assert_eq!(entries(&app, &t, &doc2).await["suggestions"], json!([]));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_assistant_only_uses_accounts_the_member_sees(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str()).await;
    let ana = ana.json["token"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        "/api/accounts",
        Some(&ana),
        Some(json!({
            "name": "Épargne Ana", "kind": "savings", "opening_balance_minor": 0, "space": "mine"
        })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let r = send(&app, "POST", "/api/accounts", Some(&t), Some(json!({
        "name": "Compte commun", "kind": "checking", "opening_balance_minor": 0, "space": "family"
    }))).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let tok = send(
        &app,
        "POST",
        "/api/tokens",
        Some(&t),
        Some(json!({"name": "agent"})),
    )
    .await;
    let agent = tok.json["secret"].as_str().unwrap().to_string();
    let mut x = reading("receipt", 0.8);
    x["issuer"] = json!("Coop");
    x["money"]["amount"] = json!(12.5);
    x["money"]["currency"] = json!("CHF");
    let doc = read_as(&app, &state, &t, "ticket.txt", x).await;

    let (err, v) = tool(
        &app,
        &agent,
        "add_document_entry",
        json!({"id": doc, "target": "expense", "account": "Épargne Ana"}),
    )
    .await;
    assert!(err, "{v}");
    let (err, v) = tool(
        &app,
        &agent,
        "add_document_entry",
        json!({"id": doc, "target": "expense", "account": "Compte commun"}),
    )
    .await;
    assert!(!err, "{v}");
    assert_eq!(v["created"]["amount_minor"], -1250);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_letter_with_two_policies_and_two_dates_suggests_each(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let mut x = reading("insurance", 0.8);
    let premium = |name: &str, amount: f64| {
        json!({ "name": name, "amount": amount, "currency": "CHF", "interval": "year",
                "start_date": "2027-01-01", "notice_days": 90, "end_date": "" })
    };
    x["recurrings"] = json!([
        premium("Vaudoise ménage", 312.0),
        premium("Vaudoise RC", 128.0)
    ]);
    x["appointments"] = json!([
        { "title": "Visite de l'expert", "date": "2027-01-12", "time": "10:00", "location": "" },
        { "title": "Renouvellement", "date": "2027-11-30", "time": "", "location": "" }
    ]);
    let doc = read_as(&app, &state, &t, "polices.txt", x).await;
    let keys = |e: &Value| -> Vec<String> {
        e["suggestions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["key"].as_str().unwrap().to_string())
            .collect()
    };
    let e = entries(&app, &t, &doc).await;
    assert_eq!(
        keys(&e),
        ["subscription:0", "subscription:1", "event:0", "event:1"]
    );
    assert_eq!(e["suggestions"][1]["name"], "Vaudoise RC");
    assert_eq!(e["suggestions"][1]["amount_minor"], 12800);

    // Adding one policy leaves the other suggested.
    let r = send(
        &app,
        "POST",
        &format!("/api/documents/{doc}/entries"),
        Some(&t),
        Some(e["suggestions"][0].clone()),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let e = entries(&app, &t, &doc).await;
    assert_eq!(keys(&e), ["subscription:1", "event:0", "event:1"]);
    assert_eq!(e["links"].as_array().unwrap().len(), 1);

    // One appointment dismissed, by its key; a key of another kind is refused.
    let r = send(
        &app,
        "POST",
        &format!("/api/documents/{doc}/entries/event/dismiss?key=event:0"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let r = send(
        &app,
        "POST",
        &format!("/api/documents/{doc}/entries/bill/dismiss?key=event:1"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 400);
    let mut wrong = e["suggestions"][0].clone();
    wrong["key"] = json!("event:1");
    let r = send(
        &app,
        "POST",
        &format!("/api/documents/{doc}/entries"),
        Some(&t),
        Some(wrong),
    )
    .await;
    assert_eq!(r.status, 400);
    assert_eq!(
        keys(&entries(&app, &t, &doc).await),
        ["subscription:1", "event:1"]
    );

    // The assistant adds the other policy and the other appointment by their keys.
    let tok = send(
        &app,
        "POST",
        "/api/tokens",
        Some(&t),
        Some(json!({"name": "agent"})),
    )
    .await;
    let agent = tok.json["secret"].as_str().unwrap().to_string();
    let (err, v) = tool(
        &app,
        &agent,
        "add_document_entry",
        json!({"id": doc, "target": "event", "key": "event:1"}),
    )
    .await;
    assert!(!err, "{v}");
    assert_eq!(v["created"]["title"], "Renouvellement");
    let (err, v) = tool(
        &app,
        &agent,
        "add_document_entry",
        json!({"id": doc, "target": "subscription", "key": "subscription:1"}),
    )
    .await;
    assert!(!err, "{v}");
    assert_eq!(v["created"]["title"], "Vaudoise RC");
    let e = entries(&app, &t, &doc).await;
    assert_eq!(e["suggestions"], json!([]));
    assert_eq!(e["links"].as_array().unwrap().len(), 3);
}
