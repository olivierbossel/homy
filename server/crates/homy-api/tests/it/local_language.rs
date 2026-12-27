//! Language models on this server, with a stand-in for llama.cpp (`scripts/fakes/llama-server.mjs`).

use crate::common;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::path::PathBuf;

const GGUF_SHA: &str = "a3b4e3b3b3f1a1cbd4c4ab7b4a9e4f6b9f3f7b1a0c2d7e5f8a9b0c1d2e3f4a5b";

fn model(id: &str, memory: u64, quality: u8, file: &str, sha: &str, size: u64) -> Value {
    json!({ "id": id, "name": id, "description": "", "capabilities": ["language"],
        "license": "MIT", "license_url": "", "commercial_use": true, "source": "",
        "llm": { "memory": memory, "active": 1000, "context": 4096, "quality": quality },
        "files": [{ "name": "model.gguf", "url": file, "sha256": sha, "size": size }] })
}

/// A server with three language models: a small one, a better one, and one no server can hold.
fn env(name: &str) -> Vec<(String, String)> {
    use sha2::{Digest, Sha256};
    let dir = std::env::temp_dir().join(format!("homy-llm-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("m.gguf"), "weights").unwrap();
    let sha = Sha256::digest("weights")
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let mut catalog = json!({ "models": [
        model("small", 1000, 1, "m.gguf", &sha, 7),
        model("better", 2000, 2, "m.gguf", &sha, 7),
        model("huge", 9_000_000_000_000_000, 3, "m.gguf", &sha, 7),
        // More than any disk has.
        model("endless", 1000, 0, "m.gguf", GGUF_SHA, 9_000_000_000_000_000),
    ]});
    // The others were never tested, like the models of a catalog made before scores.
    catalog["models"][1]["tests"] = json!({
        "scores": [{ "task": "reading", "right": 27, "of": 28 }], "bill_seconds": [12, 16] });
    let path = dir.join("catalog.json");
    std::fs::write(&path, catalog.to_string()).unwrap();
    let fake = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../scripts/fakes/llama-server.mjs")
        .canonicalize()
        .unwrap();
    [
        ("HOMY_DATA_DIR", dir),
        ("HOMY_MODEL_CATALOG", path),
        ("HOMY_LLAMA_SERVER", fake),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.display().to_string()))
    .collect()
}

fn start(db: PgPool, name: &str) -> (axum::Router, homy_api::state::AppState) {
    let env = env(name);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    test_app_with_state(db, &env)
}

async fn choose(app: &axum::Router, t: &str, cap: &str, model: &str) -> TestResponse {
    send(
        app,
        "PUT",
        &format!("/api/ai/capabilities/{cap}"),
        Some(t),
        Some(json!({ "source": "local", "model_id": model })),
    )
    .await
}

async fn wait_ready(app: &axum::Router, t: &str, id: &str) -> Value {
    for _ in 0..200 {
        let r = send(app, "GET", "/api/instance/models", Some(t), None).await;
        let m = r.json["models"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == id)
            .unwrap()
            .clone();
        if m["status"] == "ready" && m["language"]["read_ms"].is_number() {
            return m;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("{id} never got ready");
}

fn state_of<'a>(settings: &'a Value, cap: &str) -> &'a Value {
    settings["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["capability"] == cap)
        .unwrap()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn advice_says_what_suits_the_server(db: PgPool) {
    let (app, _) = start(db, "advice");
    let t = owner(&app).await;
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    let fit = |id: &str| {
        let m = r.json["local_models"].as_array().unwrap();
        m.iter().find(|m| m["id"] == id).unwrap()["language"]["fit"].clone()
    };
    assert_eq!(fit("better"), "recommended");
    assert_eq!(fit("small"), "good");
    assert_eq!(fit("huge"), "too_big");
    assert!(r.json["hardware"]["memory"].as_u64().unwrap() > 0);
    // What the tests found, for the installation admin and for who chooses.
    let o = send(&app, "GET", "/api/instance/models", Some(&t), None).await;
    assert!(o.json["disk_free"].as_u64().unwrap() > 0);
    for models in [&o.json["models"], &r.json["local_models"]] {
        let tests = |id: &str| {
            let m = models.as_array().unwrap().iter().find(|m| m["id"] == id);
            m.unwrap()["tests"].clone()
        };
        assert_eq!(tests("better")["scores"][0]["right"], 27);
        assert_eq!(tests("better")["bill_seconds"], json!([12, 16]));
        assert_eq!(tests("small"), Value::Null);
    }
    // Nothing this large comes or is used by itself.
    assert_eq!(state_of(&r.json, "chat")["source"], "off");
    assert_eq!(state_of(&r.json, "chat")["default_model"], Value::Null);

    // What can't work is refused before anything is chosen or downloaded.
    let r = choose(&app, &t, "chat", "huge").await;
    assert_eq!(r.status, 400);
    assert!(r.json.to_string().contains("of memory"), "{:?}", r.json);
    let r = choose(&app, &t, "chat", "endless").await;
    assert_eq!(r.status, 400);
    assert!(r.json.to_string().contains("disk space"), "{:?}", r.json);
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(state_of(&r.json, "chat")["source"], "off");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn choosing_a_model_is_all_it_takes(db: PgPool) {
    let (app, state) = start(db.clone(), "choose");
    let t = owner(&app).await;
    let ask = |text: &'static str| {
        let (app, t) = (app.clone(), t.clone());
        async move {
            let body = json!({ "text": text });
            send(
                &app,
                "POST",
                "/api/assistant/messages",
                Some(&t),
                Some(body),
            )
            .await
        }
    };
    assert_eq!(ask("hello").await.status, 409, "no AI yet");

    let r = choose(&app, &t, "chat", "small").await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let m = wait_ready(&app, &t, "small").await;
    assert_eq!(m["households"], 1);
    let r = ask("hello").await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert!(
        r.json.to_string().contains("Answered by small"),
        "{:?}",
        r.json
    );

    // Another model for another use takes its place in memory, and the first comes back.
    for c in ["document_reading", "sorting", "photo_captions"] {
        assert_eq!(choose(&app, &t, c, "better").await.status, 200, "{c}");
    }
    wait_ready(&app, &t, "better").await;
    let r = send(
        &app,
        "POST",
        "/api/ai/capabilities/sorting/test",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["ok"], true, "{:?}", r.json);
    assert_eq!(state.models.llm.loaded().await.as_deref(), Some("better"));
    assert!(
        ask("hello")
            .await
            .json
            .to_string()
            .contains("Answered by small")
    );

    // A crash is an error for that message only.
    let r = ask("CRASH").await;
    assert_eq!(r.status, 503, "{:?}", r.json);
    assert!(
        r.json.to_string().contains("the model stopped"),
        "{:?}",
        r.json
    );
    let r = ask("SAY:back").await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert!(r.json.to_string().contains("back"));

    // It is counted like any other AI.
    let used: i64 = sqlx::query_scalar(
        "SELECT coalesce(sum(calls), 0)::bigint FROM ai_usage WHERE kind = 'chat'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(used >= 3, "{used}");

    // Deleting it stops it, and the assistant goes back to off.
    let path = "/api/instance/models/small";
    assert_eq!(send(&app, "DELETE", path, Some(&t), None).await.status, 204);
    assert_eq!(state.models.llm.loaded().await, None);
    assert_eq!(ask("hello").await.status, 409);
    state.models.llm.stop().await;
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn members_only_choose_what_is_there(db: PgPool) {
    let mut env = env("members");
    env.push(("HOMY_ALLOW_SIGNUP".into(), "true".into()));
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let (app, state) = test_app_with_state(db, &env);
    let t = owner(&app).await;
    // The owner of another household is no installation admin.
    let other = register(&app, "other@example.com", None).await;
    let other = other.json["token"].as_str().unwrap().to_string();
    assert_eq!(choose(&app, &other, "chat", "small").await.status, 400);
    let path = "/api/instance/models/small";
    assert_eq!(
        send(&app, "PUT", path, Some(&other), None).await.status,
        403
    );

    assert_eq!(send(&app, "PUT", path, Some(&t), None).await.status, 202);
    wait_ready(&app, &t, "small").await;
    assert_eq!(choose(&app, &other, "chat", "small").await.status, 200);
    state.models.llm.stop().await;
}

/// A download cut short by a restart goes on by itself; cancelling one forgets it.
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn downloads_resume_and_can_be_cancelled(db: PgPool) {
    let (app, state) = start(db.clone(), "resume");
    let t = owner(&app).await;
    sqlx::query(
        "INSERT INTO ai_models (id, status, bytes_total) VALUES ('small', 'downloading', 7)",
    )
    .execute(&db)
    .await
    .unwrap();
    let dir = state.models.store.dir("small");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("model.gguf.part"), "wei").unwrap();
    let interrupted = homy_core::models::recover(&db).await.unwrap();
    assert_eq!(interrupted, ["small"]);
    homy_core::models::resume(&db, &state.models, &state.config.ai, &interrupted).await;
    wait_ready(&app, &t, "small").await;
    state.models.llm.stop().await;

    // A source that never ends.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/m.gguf", listener.local_addr().unwrap());
    let (dir, catalog) = {
        let e = env("cancel");
        let get = |k: &str| PathBuf::from(&e.iter().find(|(n, _)| n == k).unwrap().1);
        (get("HOMY_DATA_DIR"), get("HOMY_MODEL_CATALOG"))
    };
    let c = json!({ "models": [model("small", 1000, 1, &url, GGUF_SHA, 7)] });
    std::fs::write(&catalog, c.to_string()).unwrap();
    let (app, _) = test_app_with_state(
        db,
        &[
            ("HOMY_DATA_DIR", dir.to_str().unwrap()),
            ("HOMY_MODEL_CATALOG", catalog.to_str().unwrap()),
            ("HOMY_LLAMA_SERVER", "/nowhere"),
        ],
    );
    assert_eq!(choose(&app, &t, "chat", "small").await.status, 200);
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(r.json["local_models"][0]["status"], "downloading");
    let path = "/api/instance/models/small";
    assert_eq!(send(&app, "DELETE", path, Some(&t), None).await.status, 204);
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(r.json["local_models"][0]["status"], "available");
    assert_eq!(state_of(&r.json, "chat")["source"], "off");
}
