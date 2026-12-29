use crate::common;
use axum::{Router, body::Body, http::Request, routing::post};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// A fake Ollama that answers every chat with `extraction` and every embed with a fixed vector.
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

fn extraction(kind: &str, confidence: f64) -> Value {
    json!({
        "kind": kind, "title": "Swisscom – décembre 2026", "date": "2026-12-01",
        "issuer": "Swisscom", "tags": ["Telecom", "internet"], "summary": "Monthly internet bill, due 31 Dec.",
        "text": "Swisscom SA Facture Total CHF 84.50", "confidence": confidence,
        "money": { "payee": "Swisscom", "amount": 84.5, "currency": "chf", "due_date": "2026-12-31",
                   "reference": "21 00000 00003 13947 14300 09017", "iban": "CH44 3199 9123 0008 8901 2" }
    })
}

async fn send_file(
    app: &Router,
    token: &str,
    name: &str,
    mime: &str,
    bytes: &[u8],
) -> (u16, Value) {
    let b = "homyboundary";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"note\"\r\n\r\nfrom telegram\r\n--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: {mime}\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post("/api/inbox")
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

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn agent_upload_without_ai_goes_to_review_and_files(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[("HOMY_AI_PROVIDER", "off")]);
    let t = owner(&app).await;
    let tok = send(
        &app,
        "POST",
        "/api/tokens",
        Some(&t),
        Some(json!({"name":"openclaw"})),
    )
    .await;
    let agent = tok.json["secret"].as_str().unwrap().to_string();

    let (status, item) = send_file(
        &app,
        &agent,
        "facture.jpg",
        "image/jpeg",
        b"\xff\xd8fakejpeg",
    )
    .await;
    assert_eq!(status, 201, "{item:?}");
    assert_eq!(item["source"], "agent");
    assert_eq!(item["status"], "processing");
    assert_eq!(item["note"], "from telegram");
    let id = item["id"].as_str().unwrap().to_string();

    let worker = homy_api::worker::worker(&state);
    assert!(worker.run_once().await.unwrap());
    let r = send(&app, "GET", &format!("/api/inbox/{id}"), Some(&t), None).await;
    assert_eq!(r.json["status"], "review");
    assert_eq!(r.json["extraction"], Value::Null);

    let list = send(&app, "GET", "/api/inbox", Some(&t), None).await;
    assert_eq!(list.json["counts"]["review"], 1);
    assert_eq!(list.json["items"].as_array().unwrap().len(), 1);

    let r = send(&app, "POST", &format!("/api/inbox/{id}/file"), Some(&t),
        Some(json!({"target": "document", "title": "Facture Swisscom", "kind": "invoice", "tags": ["Telecom"]}))).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["status"], "filed");
    assert_eq!(r.json["filed_as"], "document");
    let doc_id = r.json["filed_id"].as_str().unwrap().to_string();
    let doc = send(
        &app,
        "GET",
        &format!("/api/documents/{doc_id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(doc.json["title"], "Facture Swisscom");
    assert_eq!(doc.json["tags"], json!(["telecom"]));
    assert_eq!(doc.json["filename"], "facture.jpg");

    // filing twice conflicts; deleting the inbox item keeps the document's file
    assert_eq!(
        send(
            &app,
            "POST",
            &format!("/api/inbox/{id}/file"),
            Some(&t),
            Some(json!({"target":"document"}))
        )
        .await
        .status,
        409
    );
    assert_eq!(
        send(&app, "DELETE", &format!("/api/inbox/{id}"), Some(&t), None)
            .await
            .status,
        204
    );
    let req = Request::get(format!("/api/documents/{doc_id}/file"))
        .header("authorization", format!("Bearer {t}"))
        .body(Body::empty())
        .unwrap();
    let (status, _, bytes) = send_raw(&app, req).await;
    assert_eq!(
        (status, bytes.as_slice()),
        (200, b"\xff\xd8fakejpeg".as_slice())
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn confident_documents_are_filed_automatically(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    accept_from(&app, &t, Some(90)).await;
    use_ollama(&app, &t, &fake_ollama(extraction("contract", 0.95)).await).await;
    let (_, item) = send_file(&app, &t, "scan.png", "image/png", b"\x89PNGfake").await;
    let id = item["id"].as_str().unwrap();
    let worker = homy_api::worker::worker(&state);
    while worker.run_once().await.unwrap() {}

    let r = send(&app, "GET", &format!("/api/inbox/{id}"), Some(&t), None).await;
    assert_eq!(r.json["status"], "filed", "{:?}", r.json);
    assert_eq!(r.json["extraction"]["tags"], json!(["telecom", "internet"]));
    let doc_id = r.json["filed_id"].as_str().unwrap();
    let doc = send(
        &app,
        "GET",
        &format!("/api/documents/{doc_id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(doc.json["title"], "Swisscom – décembre 2026");
    assert_eq!(doc.json["kind"], "contract");
    assert_eq!(doc.json["doc_date"], "2026-12-01");
    assert_eq!(doc.json["status"], "indexed");
    assert!(doc.json["content_text"].as_str().unwrap().contains("84.50"));
    // hybrid search with the fake embedder
    let s = send(&app, "GET", "/api/documents?q=swisscom", Some(&t), None).await;
    assert_eq!(s.json["total"], 1, "{:?}", s.json);
    let (emb,): (Option<String>,) = sqlx::query_as("SELECT embed_model FROM document_chunks")
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(emb.as_deref(), Some("nomic-embed-text"));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn bills_wait_for_review(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    use_ollama(&app, &t, &fake_ollama(extraction("invoice", 0.97)).await).await;
    let (_, item) = send_file(&app, &t, "bill.jpg", "image/jpeg", b"\xff\xd8bill").await;
    let id = item["id"].as_str().unwrap();
    homy_api::worker::worker(&state).run_once().await.unwrap();
    let r = send(&app, "GET", &format!("/api/inbox/{id}"), Some(&t), None).await;
    assert_eq!(r.json["status"], "review");
    assert_eq!(r.json["suggested_kind"], "invoice");
    assert_eq!(r.json["extraction"]["money"]["amount"], 84.5);
    assert_eq!(r.json["extraction"]["money"]["currency"], "CHF");

    // dismiss, then retry brings it back to processing
    let r = send(
        &app,
        "POST",
        &format!("/api/inbox/{id}/dismiss"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["status"], "dismissed");
    let open = send(&app, "GET", "/api/inbox", Some(&t), None).await;
    assert_eq!(open.json["items"].as_array().unwrap().len(), 0);
    let r = send(
        &app,
        "POST",
        &format!("/api/inbox/{id}/retry"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["status"], "processing");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn inbox_is_household_scoped(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let t = owner(&app).await;
    let (_, item) = send_file(&app, &t, "a.txt", "text/plain", b"hello").await;
    let id = item["id"].as_str().unwrap();
    let other = register(&app, "stranger@example.com", None).await;
    let o = other.json["token"].as_str().unwrap();
    assert_eq!(
        send(&app, "GET", &format!("/api/inbox/{id}"), Some(o), None)
            .await
            .status,
        404
    );
    assert_eq!(
        send(
            &app,
            "POST",
            &format!("/api/inbox/{id}/dismiss"),
            Some(o),
            None
        )
        .await
        .status,
        404
    );
    assert_eq!(
        send(&app, "GET", "/api/inbox", Some(o), None).await.json["counts"]["processing"],
        0
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn photographed_paperwork_is_scanned_into_a_pdf(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    accept_from(&app, &t, Some(90)).await;
    use_ollama(&app, &t, &fake_ollama(extraction("contract", 0.95)).await).await;
    let photo = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../homy-core/tests/fixtures/scan/invoice-photo.jpg"
    ))
    .unwrap();
    let (_, item) = send_file(&app, &t, "IMG_2041.jpg", "image/jpeg", &photo).await;
    let id = item["id"].as_str().unwrap();
    let worker = homy_api::worker::worker(&state);
    while worker.run_once().await.unwrap() {}

    // The page was cut out of the photo and saved as a PDF, which is what gets filed.
    let r = send(&app, "GET", &format!("/api/inbox/{id}"), Some(&t), None).await;
    assert_eq!(r.json["status"], "filed", "{:?}", r.json);
    assert_eq!(r.json["filename"], "IMG_2041.pdf");
    assert_eq!(r.json["mime"], "application/pdf");
    let doc_id = r.json["filed_id"].as_str().unwrap();
    let doc = send(
        &app,
        "GET",
        &format!("/api/documents/{doc_id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(doc.json["mime"], "application/pdf");
    // The photo itself is gone: only the PDF is stored.
    let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM files WHERE mime = 'image/jpeg'")
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn photos_stay_as_sent(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    use_ollama(&app, &t, &fake_ollama(extraction("photo", 0.5)).await).await;
    let photo = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../homy-core/tests/fixtures/scan/invoice-photo.jpg"
    ))
    .unwrap();
    let (_, item) = send_file(&app, &t, "IMG_2042.jpg", "image/jpeg", &photo).await;
    let id = item["id"].as_str().unwrap();
    let worker = homy_api::worker::worker(&state);
    while worker.run_once().await.unwrap() {}
    let r = send(&app, "GET", &format!("/api/inbox/{id}"), Some(&t), None).await;
    assert_eq!(r.json["mime"], "image/jpeg", "{:?}", r.json);
}

/// Send a file and let Homy read it; the item as the member then sees it.
async fn read_item(app: &Router, state: &homy_api::state::AppState, t: &str) -> Value {
    let (status, item) = send_file(app, t, "scan.png", "image/png", b"\x89PNGfake").await;
    assert_eq!(status, 201, "{item:?}");
    let worker = homy_api::worker::worker(state);
    while worker.run_once().await.unwrap() {}
    let uri = format!("/api/inbox/{}", item["id"].as_str().unwrap());
    send(app, "GET", &uri, Some(t), None).await.json
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_threshold_decides_what_waits(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    use_ollama(&app, &t, &fake_ollama(extraction("contract", 0.99)).await).await;
    // Nothing is accepted by itself until the member says so.
    let r = send(&app, "GET", "/api/inbox/settings", Some(&t), None).await;
    assert_eq!(r.json, json!({ "accept_from": null }));
    let item = read_item(&app, &state, &t).await;
    assert_eq!(
        (&item["status"], &item["score"]),
        (&json!("review"), &json!(99))
    );

    accept_from(&app, &t, Some(100)).await;
    assert_eq!(read_item(&app, &state, &t).await["status"], "review");
    accept_from(&app, &t, Some(99)).await;
    let item = read_item(&app, &state, &t).await;
    assert_eq!(
        (&item["status"], &item["accepted_by_homy"]),
        (&json!("filed"), &json!(true))
    );

    // It is still told, apart from what waits.
    let feed = send(&app, "GET", "/api/inbox/feed", Some(&t), None)
        .await
        .json;
    assert_eq!(feed["entries"].as_array().unwrap().len(), 2);
    assert_eq!(feed["entries"][0]["thing"]["kind"], "document");
    assert_eq!(feed["accepted"][0]["id"], item["id"]);

    // Where it belongs is off: it waits for the member, and says nothing else.
    let body = json!({ "enabled": ["calendar"] });
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&t),
        Some(body),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let item = read_item(&app, &state, &t).await;
    assert_eq!(
        (&item["status"], &item["accepted_by_homy"]),
        (&json!("review"), &json!(false))
    );

    for bad in [0, 101] {
        let body = json!({ "accept_from": bad });
        let r = send(&app, "PUT", "/api/inbox/settings", Some(&t), Some(body)).await;
        assert_eq!(r.status, 400, "{bad}");
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn bills_follow_the_threshold_once_they_can_be_paid(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    accept_from(&app, &t, Some(40)).await;
    use_ollama(&app, &t, &fake_ollama(extraction("invoice", 0.97)).await).await;
    let item = read_item(&app, &state, &t).await;
    assert_eq!(
        (&item["status"], &item["filed_as"]),
        (&json!("filed"), &json!("invoice"))
    );

    // Without its amount it waits, however low the threshold.
    let mut unknown = extraction("invoice", 0.97);
    unknown["money"]["amount"] = json!(0);
    use_ollama(&app, &t, &fake_ollama(unknown).await).await;
    let item = read_item(&app, &state, &t).await;
    assert_eq!(item["status"], "review");
    assert_eq!(item["score"], 50);
    assert_eq!(item["missing"], json!(["amount"]));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn what_simple_rules_guess_always_waits(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[("HOMY_AI_PROVIDER", "off")]);
    let t = owner(&app).await;
    accept_from(&app, &t, Some(1)).await;
    let bill = "Électricité Romande SA\nLausanne, le 3 mars 2026\nFacture n° 1187\n\
                Total à payer CHF 1'243.15\nPayable jusqu'au 02.04.2026\n";
    let (_, item) = send_file(&app, &t, "bill.txt", "text/plain", bill.as_bytes()).await;
    let worker = homy_api::worker::worker(&state);
    while worker.run_once().await.unwrap() {}
    let uri = format!("/api/inbox/{}", item["id"].as_str().unwrap());
    let r = send(&app, "GET", &uri, Some(&t), None).await;
    assert_eq!(r.json["extraction"]["guessed"], true, "{:?}", r.json);
    assert_eq!(r.json["status"], "review");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn edits_are_kept_for_accepting_and_rejecting_deletes_the_file(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    use_ollama(&app, &t, &fake_ollama(extraction("invoice", 0.9)).await).await;
    let item = read_item(&app, &state, &t).await;
    let uri = format!("/api/inbox/{}", item["id"].as_str().unwrap());
    let edits = json!({ "title": "Our lease", "kind": "contract", "tags": ["home"] });
    let r = send(&app, "PATCH", &uri, Some(&t), Some(edits)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["status"], "review");
    for bad in [
        json!({"kind": "spaceship"}),
        json!({"target": "bin"}),
        json!({"amount_minor": -1}),
    ] {
        let r = send(&app, "PATCH", &uri, Some(&t), Some(bad)).await;
        assert_eq!(r.status, 400, "{:?}", r.json);
    }

    // Accepted without saying anything more, as from the list.
    let r = send(
        &app,
        "POST",
        &format!("{uri}/file"),
        Some(&t),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(
        (&r.json["filed_as"], &r.json["accepted_by_homy"]),
        (&json!("document"), &json!(false))
    );
    let doc = format!("/api/documents/{}", r.json["filed_id"].as_str().unwrap());
    let doc = send(&app, "GET", &doc, Some(&t), None).await.json;
    assert_eq!(
        (&doc["title"], &doc["kind"]),
        (&json!("Our lease"), &json!("contract"))
    );
    assert_eq!(doc["tags"], json!(["home"]));
    let r = send(&app, "PATCH", &uri, Some(&t), Some(json!({}))).await;
    assert_eq!(r.status, 409);

    // A rejected one leaves nothing behind.
    let item = read_item(&app, &state, &t).await;
    let files = "SELECT count(*) FROM files";
    let before: i64 = sqlx::query_scalar(files)
        .fetch_one(&state.db)
        .await
        .unwrap();
    let uri = format!("/api/inbox/{}", item["id"].as_str().unwrap());
    assert_eq!(send(&app, "DELETE", &uri, Some(&t), None).await.status, 204);
    let after: i64 = sqlx::query_scalar(files)
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(after, before - 1);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn invitations_wait_in_the_feed_of_the_guest(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let invite = json!({"role": "member"});
    let uri = "/api/households/current/invites";
    let inv = send(&app, "POST", uri, Some(&t), Some(invite)).await;
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str()).await;
    let ana = ana.json["token"].as_str().unwrap().to_string();
    let event = json!({"title": "Dinner", "starts_at": "2099-01-05T18:00:00Z", "guests": [{"email": "ana@example.com"}]});
    let ev = send(&app, "POST", "/api/events", Some(&t), Some(event)).await;
    assert_eq!(ev.status, 201, "{:?}", ev.json);

    let entries = async |who: &str| {
        let r = send(&app, "GET", "/api/inbox/feed", Some(who), None).await;
        assert_eq!(r.status, 200, "{:?}", r.json);
        r.json["entries"].as_array().unwrap().clone()
    };
    assert!(entries(&t).await.is_empty());
    let waiting = entries(&ana).await;
    assert_eq!(waiting[0]["thing"]["kind"], "event", "{waiting:?}");
    assert_eq!(waiting[0]["thing"]["event"]["title"], "Dinner");
    let uri = format!("/api/events/{}/answer", ev.json["id"].as_str().unwrap());
    let r = send(
        &app,
        "POST",
        &uri,
        Some(&ana),
        Some(json!({"answer": "tentative"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert!(entries(&ana).await.is_empty());
}
