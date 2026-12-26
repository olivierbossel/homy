//! Translating the text of documents. The model here is a stand-in that writes in capitals.

use crate::channels::serve;
use crate::common;
use axum::{Router, body::Body, http::Request, response::IntoResponse, routing::post};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

const LETTER: &str = "Sehr geehrte Frau Keller\n\nDie Prüfung ist am 3. März.\n";

#[derive(Default)]
struct Model {
    calls: AtomicUsize,
    /// Fail on texts with this word.
    broken: AtomicBool,
}

async fn fake_model(state: Arc<Model>) -> String {
    serve(Router::new().route(
        "/api/chat",
        post(move |axum::Json(body): axum::Json<Value>| {
            let state = state.clone();
            async move {
                let system = body["messages"][0]["content"].as_str().unwrap();
                let user = body["messages"][1]["content"].as_str().unwrap();
                if system.contains("connectivity") {
                    return axum::Json(json!({"message": {"content": "OK"}})).into_response();
                }
                assert!(system.contains("into French"), "{system}");
                state.calls.fetch_add(1, Ordering::SeqCst);
                let text = user
                    .split_once("<document>\n")
                    .and_then(|(_, t)| t.rsplit_once("\n</document>"))
                    .unwrap()
                    .0;
                if state.broken.load(Ordering::SeqCst) && text.contains("ENDE") {
                    return axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response();
                }
                axum::Json(json!({
                    "message": {"role": "assistant", "content": text.to_uppercase()},
                    "done_reason": "stop", "prompt_eval_count": 100, "eval_count": 40,
                }))
                .into_response()
            }
        }),
    ))
    .await
}

/// Documents are read without AI; translation uses the stand-in.
async fn translate_with(app: &Router, t: &str, url: &str) {
    let r = send(
        app,
        "POST",
        "/api/ai/providers",
        Some(t),
        Some(json!({"kind": "ollama", "base_url": url, "model": "test"})),
    )
    .await;
    let r = set(
        app,
        t,
        json!({"source": "provider", "provider_id": r.json["id"]}),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

async fn set(app: &Router, t: &str, choice: Value) -> TestResponse {
    send(
        app,
        "PUT",
        "/api/ai/capabilities/translation",
        Some(t),
        Some(choice),
    )
    .await
}

async fn document(
    state: &homy_api::state::AppState,
    app: &Router,
    t: &str,
    space: &str,
    text: &str,
) -> String {
    let b = "homyboundary";
    let body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\n{space}\r\n--{b}\r\n\
         Content-Disposition: form-data; name=\"file\"; filename=\"brief.txt\"\r\n\
         Content-Type: text/plain\r\n\r\n{text}\r\n--{b}--\r\n"
    );
    let req = Request::post("/api/documents")
        .header("authorization", format!("Bearer {t}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    assert_eq!(status, 201);
    drain(state, 20).await;
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    v["id"].as_str().unwrap().to_string()
}

async fn translate(app: &Router, t: &str, id: &str, again: bool) -> TestResponse {
    send(
        app,
        "POST",
        &format!("/api/documents/{id}/translations"),
        Some(t),
        Some(json!({"lang": "fr", "again": again})),
    )
    .await
}

async fn french(app: &Router, t: &str, id: &str) -> TestResponse {
    let path = format!("/api/documents/{id}/translations/fr");
    send(app, "GET", &path, Some(t), None).await
}

async fn list(app: &Router, t: &str, id: &str) -> Value {
    let path = format!("/api/documents/{id}/translations");
    send(app, "GET", &path, Some(t), None).await.json
}

/// Owner and a second member, with the member's id.
async fn two(app: &Router) -> (String, String, String) {
    let t = owner(app).await;
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let m = register(app, "ana@example.com", inv.json["code"].as_str()).await;
    (
        t,
        m.json["token"].as_str().unwrap().into(),
        m.json["user"]["id"].as_str().unwrap().into(),
    )
}

async fn policy(app: &Router, t: &str, member: &str, change: Value) {
    let path = format!("/api/households/current/members/{member}/policy");
    let r = send(app, "PATCH", &path, Some(t), Some(change)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_document_is_translated_once_for_everyone_who_sees_it(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let (t, ana, ana_id) = two(&app).await;
    let id = document(&state, &app, &t, "family", LETTER).await;
    let private = document(&state, &app, &t, "mine", LETTER).await;

    // Nothing translates yet, and there is no way without AI.
    let l = list(&app, &t, &id).await;
    assert_eq!(l["access"], "not_set_up");
    assert_eq!(l["items"], json!([]));
    assert_eq!(translate(&app, &t, &id, false).await.status, 409);
    assert_eq!(set(&app, &t, json!({"source": "simple"})).await.status, 400);

    let model = Arc::new(Model::default());
    translate_with(&app, &t, &fake_model(model.clone()).await).await;
    assert_eq!(list(&app, &t, &id).await["access"], "ready");
    let r = translate(&app, &t, &id, false).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["status"], "pending");
    assert_eq!((&r.json["done"], &r.json["total"]), (&json!(0), &json!(1)));
    // Asking again while it is on its way starts nothing.
    assert_eq!(translate(&app, &ana, &id, true).await.status, 200);
    drain(&state, 10).await;

    // Another member reads it, line breaks included, and nothing more is sent.
    let r = translate(&app, &ana, &id, false).await;
    assert_eq!(r.json["status"], "ready");
    let read: String = sqlx::query_scalar("SELECT content_text FROM documents WHERE id = $1::uuid")
        .bind(&id)
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(read.contains("Keller\n\nDie"), "{read}");
    assert_eq!(r.json["text"], read.to_uppercase());
    assert_eq!(french(&app, &ana, &id).await.json["text"], r.json["text"]);
    assert_eq!(model.calls.load(Ordering::SeqCst), 1);
    // It counts once, for who asked, with its tokens.
    let used: Vec<(uuid::Uuid, i32, i64)> = sqlx::query_as(
        "SELECT user_id, calls, output_tokens::BIGINT FROM ai_usage WHERE kind = 'scan'",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(used.len(), 1);
    assert_eq!((used[0].1, used[0].2), (1, 40));
    assert_ne!(used[0].0.to_string(), ana_id);

    // Another member's own document stays theirs.
    assert_eq!(translate(&app, &t, &private, false).await.status, 200);
    drain(&state, 10).await;
    assert_eq!(translate(&app, &ana, &private, false).await.status, 404);
    assert_eq!(french(&app, &ana, &private).await.status, 404);
    let path = format!("/api/documents/{private}/translations/fr");
    let r = send(&app, "DELETE", &path, Some(&ana), None).await;
    assert_eq!(r.status, 404);

    // What was translated can be read after translation is turned off.
    assert_eq!(set(&app, &t, json!({"source": "off"})).await.status, 200);
    assert_eq!(list(&app, &t, &id).await["access"], "not_set_up");
    assert_eq!(french(&app, &t, &id).await.status, 200);
    assert_eq!(translate(&app, &t, &id, true).await.status, 409);
    assert_eq!(french(&app, &t, &id).await.status, 200);

    let path = format!("/api/documents/{id}/translations/fr");
    let r = send(&app, "DELETE", &path, Some(&ana), None).await;
    assert_eq!(r.status, 204);
    assert_eq!(french(&app, &t, &id).await.status, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_long_document_goes_on_where_it_failed(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let model = Arc::new(Model::default());
    translate_with(&app, &t, &fake_model(model.clone()).await).await;
    let text = format!("{}\n\nENDE", "Ein Satz.\n\n".repeat(600));
    let id = document(&state, &app, &t, "family", &text).await;

    model.broken.store(true, Ordering::SeqCst);
    let total = translate(&app, &t, &id, false).await.json["total"]
        .as_i64()
        .unwrap();
    assert!(total > 2);
    drain(&state, 20).await;
    let r = french(&app, &t, &id).await.json;
    assert_eq!(r["status"], "failed");
    assert_eq!(r["done"], total - 1);
    assert!(r["text"].as_str().unwrap().starts_with("EIN SATZ."));

    model.broken.store(false, Ordering::SeqCst);
    let before = model.calls.load(Ordering::SeqCst);
    assert_eq!(
        translate(&app, &t, &id, false).await.json["status"],
        "pending"
    );
    drain(&state, 20).await;
    let r = french(&app, &t, &id).await.json;
    assert_eq!(r["status"], "ready");
    assert_eq!(
        r["text"].as_str().unwrap().trim(),
        text.to_uppercase().trim()
    );
    // Only the last part was made, and trying again isn't counted.
    assert_eq!(model.calls.load(Ordering::SeqCst), before + 1);
    let calls: i32 = sqlx::query_scalar("SELECT calls FROM ai_usage WHERE kind = 'scan'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(calls, 1);

    // The document is read again and says something else.
    sqlx::query("UPDATE documents SET content_text = 'Neu.'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(list(&app, &t, &id).await["items"][0]["outdated"], true);
    assert_eq!(translate(&app, &t, &id, true).await.json["outdated"], false);
    drain(&state, 10).await;
    assert_eq!(french(&app, &t, &id).await.json["text"], "NEU.");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn members_limits_and_documents_without_text(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let (t, ana, ana_id) = two(&app).await;
    let model = Arc::new(Model::default());
    translate_with(&app, &t, &fake_model(model.clone()).await).await;
    let id = document(&state, &app, &t, "family", LETTER).await;

    policy(&app, &t, &ana_id, json!({"ai_monthly_scans": 0})).await;
    assert_eq!(list(&app, &ana, &id).await["access"], "limit_reached");
    let r = translate(&app, &ana, &id, false).await;
    assert_eq!(r.status, 409);
    assert!(
        r.json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("limit of 0")
    );
    policy(&app, &t, &ana_id, json!({"ai_enabled": false})).await;
    assert_eq!(list(&app, &ana, &id).await["access"], "not_allowed");
    assert_eq!(translate(&app, &ana, &id, false).await.status, 409);
    // They still read what others had translated.
    translate(&app, &t, &id, false).await;
    drain(&state, 10).await;
    assert_eq!(french(&app, &ana, &id).await.json["status"], "ready");

    let path = format!("/api/documents/{id}/translations");
    let r = send(&app, "POST", &path, Some(&t), Some(json!({"lang": "xx"}))).await;
    assert_eq!(r.status, 400);
    let empty = document(&state, &app, &t, "family", "  ").await;
    let r = translate(&app, &t, &empty, false).await;
    assert_eq!(r.status, 409);
    assert!(
        r.json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("no text")
    );
    // A text without a word needs no model.
    let numbers = document(&state, &app, &t, "family", "12.50 / 2026").await;
    let before = model.calls.load(Ordering::SeqCst);
    translate(&app, &t, &numbers, false).await;
    drain(&state, 10).await;
    assert_eq!(
        french(&app, &t, &numbers).await.json["text"],
        "12.50 / 2026"
    );
    assert_eq!(model.calls.load(Ordering::SeqCst), before);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_assistant_translates_documents(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let model = Arc::new(Model::default());
    translate_with(&app, &t, &fake_model(model.clone()).await).await;
    let id = document(&state, &app, &t, "family", LETTER).await;
    let call = async || {
        let r = send(
            &app,
            "POST",
            "/mcp",
            Some(&t),
            Some(
                json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
                "name": "translate_document", "arguments": {"id": id, "language": "fr"}}}),
            ),
        )
        .await;
        let text = r.json["result"]["content"][0]["text"].as_str().unwrap();
        serde_json::from_str::<Value>(text).unwrap()
    };
    let first = call().await;
    assert!(
        first["status"]
            .as_str()
            .unwrap()
            .starts_with("being translated")
    );
    assert_eq!(first["document"]["id"], id);
    drain(&state, 10).await;
    let second = call().await;
    assert_eq!(second["status"], "ready");
    assert_eq!(
        second["text"].as_str().unwrap().trim(),
        LETTER.to_uppercase().trim()
    );
}
