//! Searching documents by meaning with the model on this server, and reading them without AI.

use crate::common;
use axum::{Router, body::Body, http::Request, routing::post};
use common::*;
use homy_api::state::AppState;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::path::Path;

/// Models of the end-to-end tests: the default for documents knows a few words about cars, pets,
/// the flat and health, in French and English.
fn app(db: PgPool, name: &str) -> (Router, AppState) {
    let catalog =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../e2e/fixtures/models/catalog.json");
    let dir = std::env::temp_dir().join(format!("homy-search-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    test_app_with_state(
        db,
        &[
            ("HOMY_DATA_DIR", dir.to_str().unwrap()),
            ("HOMY_MODEL_CATALOG", catalog.to_str().unwrap()),
            ("HOMY_AI_PROVIDER", "off"),
        ],
    )
}

async fn send_file(
    app: &Router,
    token: &str,
    path: &str,
    name: &str,
    text: &str,
    fields: &[(&str, &str)],
) -> String {
    let b = "homyboundary";
    let mut body = String::new();
    for (k, v) in fields {
        body += &format!("--{b}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n");
    }
    body += &format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
         Content-Type: text/plain\r\n\r\n{text}\r\n--{b}--\r\n"
    );
    let req = Request::post(path)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    let v: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, 201, "{v:?}");
    v["id"].as_str().unwrap().to_string()
}

async fn titles(app: &Router, token: &str, q: &str) -> Vec<String> {
    let r = send(
        app,
        "GET",
        &format!("/api/documents?q={q}"),
        Some(token),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["title"].as_str().unwrap().to_string())
        .collect()
}

/// The models that made the household's vectors, `-` for passages without one.
async fn embedded_by(db: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT DISTINCT coalesce(embed_model, '-') FROM document_chunks ORDER BY 1")
        .fetch_all(db)
        .await
        .unwrap()
}

/// Download the default models and wait until the one for documents has queued its work.
async fn default_models(state: &AppState) {
    homy_core::models::download_defaults(&state.db, &state.models, &state.config.ai)
        .await
        .unwrap();
    for _ in 0..200 {
        let queued: i64 =
            sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind = 'documents.embed'")
                .fetch_one(&state.db)
                .await
                .unwrap();
        if queued > 0 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!("the model arrived and nothing was queued");
}

const LOCAL: &str = "local:tiny-text:1";

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn documents_are_found_by_meaning_on_this_server(db: PgPool) {
    let (app, state) = app(db.clone(), "meaning");
    let t = owner(&app).await;
    let doc = |title: &'static str, text: &'static str, fields: &'static [(&str, &str)]| {
        let (app, t) = (app.clone(), t.clone());
        async move {
            let mut f = vec![("title", title)];
            f.extend(fields);
            send_file(&app, &t, "/api/documents", "a.txt", text, &f).await
        }
    };
    // Before the model is here, words only.
    doc(
        "Skoda Octavia",
        "Première mise en circulation 2019.",
        &[("space", "family")],
    )
    .await;
    doc("Contrat", "Le loyer se paie le premier du mois.", &[]).await;
    drain(&state, 50).await;
    assert_eq!(titles(&app, &t, "car").await, Vec::<String>::new());
    assert_eq!(titles(&app, &t, "circulation").await, ["Skoda Octavia"]);
    assert_eq!(embedded_by(&db).await, ["-"]);

    // It arrives: what was there is embedded, and what comes next as it is read.
    default_models(&state).await;
    drain(&state, 50).await;
    assert_eq!(embedded_by(&db).await, [LOCAL]);
    doc("Rex", "Chien, né en 2020.", &[("space", "mine")]).await;
    drain(&state, 50).await;
    assert_eq!(embedded_by(&db).await, [LOCAL]);

    // Another word, another language; and nothing for what no document is about.
    assert_eq!(titles(&app, &t, "car").await, ["Skoda Octavia"]);
    assert_eq!(titles(&app, &t, "rent").await, ["Contrat"]);
    assert_eq!(titles(&app, &t, "dog").await, ["Rex"]);
    assert_eq!(titles(&app, &t, "vaccine").await, Vec::<String>::new());
    assert_eq!(titles(&app, &t, "quantum").await, Vec::<String>::new());

    // A member doesn't find another one's private papers by their meaning either.
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role":"member"})),
    )
    .await;
    let r = register(&app, "ana@example.com", inv.json["code"].as_str()).await;
    let ana = r.json["token"].as_str().unwrap();
    assert_eq!(titles(&app, ana, "dog").await, Vec::<String>::new());
    assert_eq!(titles(&app, ana, "car").await, ["Skoda Octavia"]);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn another_search_model_embeds_the_documents_again(db: PgPool) {
    let (app, state) = app(db.clone(), "again");
    let t = owner(&app).await;
    for i in 0..3 {
        let title = format!("Skoda {i}");
        send_file(
            &app,
            &t,
            "/api/documents",
            "a.txt",
            "Première mise en circulation.",
            &[("title", &title)],
        )
        .await;
    }
    drain(&state, 50).await;
    default_models(&state).await;
    drain(&state, 50).await;
    assert_eq!(embedded_by(&db).await, [LOCAL]);

    let fake = Router::new().route(
        "/api/embed",
        post(|body: axum::Json<Value>| async move {
            let n = body["input"].as_array().map_or(1, Vec::len);
            axum::Json(json!({ "embeddings": vec![[0.1, 0.2, 0.3]; n] }))
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, fake).await.unwrap() });
    let id = use_ollama(&app, &t, &url).await;
    drain(&state, 50).await;
    assert_eq!(embedded_by(&db).await, ["nomic-embed-text"]);

    // Another model of the provider, then without the provider: again each time.
    let path = format!("/api/ai/providers/{id}");
    let body = json!({"kind":"ollama","base_url":url,"model":"test","embed_model":"other"});
    let r = send(&app, "PUT", &path, Some(&t), Some(body)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    drain(&state, 50).await;
    assert_eq!(embedded_by(&db).await, ["other"]);
    send(&app, "DELETE", &path, Some(&t), None).await;
    drain(&state, 50).await;
    assert_eq!(embedded_by(&db).await, [LOCAL]);
    assert_eq!(titles(&app, &t, "car").await.len(), 3);

    // By words only: nothing is embedded, and nothing is lost.
    let path = "/api/ai/capabilities/embeddings";
    let r = send(
        &app,
        "PUT",
        path,
        Some(&t),
        Some(json!({"source":"simple"})),
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(titles(&app, &t, "car").await, Vec::<String>::new());
    assert_eq!(embedded_by(&db).await, [LOCAL]);
    // A model that can't embed is refused.
    let r = send(
        &app,
        "PUT",
        path,
        Some(&t),
        Some(json!({"source":"local","model_id":"tiny-tags"})),
    )
    .await;
    assert_eq!(r.status, 400);
}

const BILL: &str = "Électricité Romande SA\nRue du Lac 4, 1003 Lausanne\n\
    Lausanne, le 3 décembre 2026\nFacture n° 1187\nTotal à payer CHF 1'243.15\n\
    Payable jusqu'au 02.01.2027\nIBAN CH93 0076 2011 6238 5295 7\n";

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn without_ai_rules_suggest_and_a_member_decides(db: PgPool) {
    let (app, state) = app(db.clone(), "rules");
    let t = owner(&app).await;
    // Even a household that lets sure readings act on their own.
    let path = "/api/documents/settings";
    let mut s = send(&app, "GET", path, Some(&t), None).await.json;
    s["entries"]["auto"] = json!("confident");
    s["filing"]["preset"] = json!("standard");
    let r = send(&app, "PUT", path, Some(&t), Some(s)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);

    // The Inbox shows what was found and waits.
    let item = send_file(&app, &t, "/api/inbox", "scan.txt", BILL, &[]).await;
    drain(&state, 50).await;
    let r = send(&app, "GET", &format!("/api/inbox/{item}"), Some(&t), None).await;
    assert_eq!(r.json["status"], "review", "{:?}", r.json);
    assert_eq!(r.json["suggested_kind"], "invoice");
    let x = &r.json["extraction"];
    assert_eq!(x["guessed"], true);
    assert_eq!(x["date"], "2026-12-03");
    assert_eq!(x["money"]["payee"], "Électricité Romande SA");
    assert_eq!(x["money"]["amount"], 1243.15);
    assert_eq!(x["money"]["due_date"], "2027-01-02");
    assert_eq!(x["money"]["iban"], "CH93 0076 2011 6238 5295 7");

    // A document gets its kind and date, and a bill to add; no folder, no bill, no tag.
    let doc = send_file(&app, &t, "/api/documents", "bill.txt", BILL, &[]).await;
    drain(&state, 50).await;
    let r = send(
        &app,
        "GET",
        &format!("/api/documents/{doc}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["kind"], "invoice", "{:?}", r.json);
    assert_eq!(r.json["doc_date"], "2026-12-03");
    assert_eq!(r.json["title"], "bill");
    assert_eq!(r.json["folder_id"], Value::Null);
    assert!(
        !r.json["tags"]
            .to_string()
            .to_lowercase()
            .contains("romande"),
        "{:?}",
        r.json["tags"]
    );
    let r = send(
        &app,
        "GET",
        &format!("/api/documents/{doc}/entries"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["links"], json!([]), "{:?}", r.json);
    assert_eq!(r.json["suggestions"][0]["amount_minor"], 124315);
    let bills: i64 = sqlx::query_scalar("SELECT count(*) FROM invoices")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(bills, 0);

    // A kind the member chose is filed by the household's rules, as before.
    let own = send_file(
        &app,
        &t,
        "/api/documents",
        "own.txt",
        BILL,
        &[("kind", "invoice")],
    )
    .await;
    drain(&state, 50).await;
    let r = send(
        &app,
        "GET",
        &format!("/api/documents/{own}"),
        Some(&t),
        None,
    )
    .await;
    assert_ne!(r.json["folder_id"], Value::Null, "{:?}", r.json);

    // Nothing to say about a list: it waits without suggestions.
    let list = "Mon sac pour le camp\nskis, bâtons, chaussures, casque, gants, bonnet, pyjama";
    let item = send_file(&app, &t, "/api/inbox", "list.txt", list, &[]).await;
    drain(&state, 50).await;
    let r = send(&app, "GET", &format!("/api/inbox/{item}"), Some(&t), None).await;
    assert_eq!(r.json["status"], "review");
    assert_eq!(r.json["extraction"], Value::Null);
}
