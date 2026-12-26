use crate::common;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::path::PathBuf;

async fn member(app: &axum::Router, owner: &str) -> String {
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(owner),
        Some(json!({"role":"member"})),
    )
    .await;
    let code = inv.json["code"].as_str().unwrap();
    let r = register(app, "kid@example.com", Some(code)).await;
    r.json["token"].as_str().unwrap().to_string()
}

fn cap<'a>(settings: &'a Value, name: &str) -> &'a Value {
    settings["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["capability"] == name)
        .unwrap()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn defaults_without_server_key(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["providers"], json!([]));
    assert_eq!(r.json["server_default"]["provider"], "claude");
    assert_eq!(r.json["server_default"]["model"], "claude-opus-5-5");
    assert_eq!(r.json["server_default"]["ready"], false);
    assert_eq!(
        r.json["server_default"]["embed_model"],
        Value::Null,
        "Claude has no search model"
    );
    assert_eq!(cap(&r.json, "chat")["source"], "default");
    assert_eq!(cap(&r.json, "chat")["ready"], false);
    // What a local model can do starts with one, ready once downloaded. Faces only take those.
    for (c, source) in [
        ("photo_search", "local"),
        ("photo_captions", "simple"),
        ("photo_documents", "local"),
        ("photo_tags", "local"),
        ("faces", "local"),
        ("document_text", "local"),
    ] {
        assert_eq!(cap(&r.json, c)["source"], source, "{c}");
        assert_eq!(cap(&r.json, c)["ready"], source == "simple", "{c}");
    }
    assert_eq!(cap(&r.json, "faces")["sources"], json!(["local", "off"]));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn providers_keep_their_keys_secret(db: PgPool) {
    let app = test_app(db.clone());
    let t = owner(&app).await;

    // Claude and OpenAI need a key.
    let r = send(
        &app,
        "POST",
        "/api/ai/providers",
        Some(&t),
        Some(json!({"kind":"claude"})),
    )
    .await;
    assert_eq!(r.status, 400);
    let body = json!({"kind":"claude","model":"claude-sonnet-5-5","api_key":"sk-ant-secret"});
    let r = send(&app, "POST", "/api/ai/providers", Some(&t), Some(body)).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let id = r.json["id"].as_str().unwrap().to_string();
    assert_eq!(r.json["name"], "Claude");
    assert_eq!(r.json["has_api_key"], true);
    assert!(!r.json.to_string().contains("sk-ant-secret"));

    // Stored sealed, never in clear.
    let (sealed, legacy): (Option<Vec<u8>>, Option<String>) =
        sqlx::query_as("SELECT api_key, legacy_key FROM ai_providers")
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(legacy.is_none());
    assert!(!String::from_utf8_lossy(&sealed.unwrap()).contains("sk-ant-secret"));

    let r = send(
        &app,
        "PUT",
        "/api/ai/capabilities/chat",
        Some(&t),
        Some(json!({"source":"provider","provider_id":id})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(cap(&r.json, "chat")["ready"], true);
    // Claude has no embeddings.
    let r = send(
        &app,
        "PUT",
        "/api/ai/capabilities/embeddings",
        Some(&t),
        Some(json!({"source":"provider","provider_id":id})),
    )
    .await;
    assert_eq!(r.status, 400);

    // Omitting the key keeps it; "" clears it (then Claude can't be saved).
    let uri = format!("/api/ai/providers/{id}");
    let r = send(
        &app,
        "PUT",
        &uri,
        Some(&t),
        Some(json!({"kind":"claude","name":"Work"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["has_api_key"], true);
    assert_eq!(r.json["model"], "claude-opus-5-5");
    let r = send(
        &app,
        "PUT",
        &uri,
        Some(&t),
        Some(json!({"kind":"claude","api_key":""})),
    )
    .await;
    assert_eq!(r.status, 400);

    // Members see the settings without keys and can't change them.
    let kid = member(&app, &t).await;
    let r = send(&app, "GET", "/api/ai/settings", Some(&kid), None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["providers"][0]["name"], "Work");
    assert!(!r.json.to_string().contains("sk-ant-secret"));
    for (method, path, body) in [
        (
            "POST",
            "/api/ai/providers".to_string(),
            json!({"kind":"ollama"}),
        ),
        ("PUT", uri.clone(), json!({"kind":"ollama"})),
        ("DELETE", uri.clone(), Value::Null),
        ("POST", format!("{uri}/test"), Value::Null),
        (
            "PUT",
            "/api/ai/capabilities/chat".into(),
            json!({"source":"off"}),
        ),
        ("POST", "/api/ai/capabilities/chat/test".into(), Value::Null),
    ] {
        let body = (!body.is_null()).then_some(body);
        let r = send(&app, method, &path, Some(&kid), body).await;
        assert_eq!(r.status, 403, "{method} {path}");
    }

    // Deleting the provider puts chat back on the server default.
    let r = send(&app, "DELETE", &uri, Some(&t), None).await;
    assert_eq!(r.status, 204);
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(cap(&r.json, "chat")["source"], "default");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn validates_providers_and_sources(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    for body in [
        json!({"kind":"ollama","base_url":"gpu:11434"}),
        json!({"kind":"compatible","model":"m"}),
        json!({"kind":"compatible","base_url":"http://lm:1234/v1"}),
        json!({"kind":"off"}),
    ] {
        let r = send(
            &app,
            "POST",
            "/api/ai/providers",
            Some(&t),
            Some(body.clone()),
        )
        .await;
        assert_eq!(r.status, 400, "{body}");
    }
    let r = send(
        &app,
        "POST",
        "/api/ai/providers",
        Some(&t),
        Some(json!({"kind":"compatible","base_url":"http://lm:1234/v1/","model":"qwen"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["base_url"], "http://lm:1234/v1");
    let id = r.json["id"].as_str().unwrap().to_string();

    // Faces never go to a provider; a compatible server embeds only with an embedding model.
    for (c, body) in [
        ("faces", json!({"source":"provider","provider_id":id})),
        (
            "photo_search",
            json!({"source":"provider","provider_id":id}),
        ),
        ("embeddings", json!({"source":"provider","provider_id":id})),
        ("photo_tags", json!({"source":"default"})),
        ("photo_tags", json!({"source":"simple"})),
        ("faces", json!({"source":"simple"})),
        ("chat", json!({"source":"simple"})),
        (
            "faces",
            json!({"source":"local","model_id":"clip-vit-b-32"}),
        ),
    ] {
        let r = send(
            &app,
            "PUT",
            &format!("/api/ai/capabilities/{c}"),
            Some(&t),
            Some(body),
        )
        .await;
        assert_eq!(r.status, 400, "{c}: {:?}", r.json);
    }
    let r = send(
        &app,
        "PUT",
        "/api/ai/capabilities/nope",
        Some(&t),
        Some(json!({"source":"off"})),
    )
    .await;
    assert_eq!(r.status, 404);

    let r = send(
        &app,
        "PUT",
        &format!("/api/ai/providers/{id}"),
        Some(&t),
        Some(
            json!({"kind":"compatible","base_url":"http://lm:1234/v1","model":"qwen",
            "embed_model":"nomic"}),
        ),
    )
    .await;
    assert_eq!(r.status, 200);
    let r = send(
        &app,
        "PUT",
        "/api/ai/capabilities/embeddings",
        Some(&t),
        Some(json!({"source":"provider","provider_id":id})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(cap(&r.json, "embeddings")["ready"], true);

    // Dropping the embedding model takes the provider off embeddings.
    send(
        &app,
        "PUT",
        &format!("/api/ai/providers/{id}"),
        Some(&t),
        Some(json!({"kind":"compatible","base_url":"http://lm:1234/v1","model":"qwen"})),
    )
    .await;
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(cap(&r.json, "embeddings")["source"], "default");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn tests_report_what_failed(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    ai_off(&app, &t).await;
    let r = send(
        &app,
        "POST",
        "/api/ai/capabilities/chat/test",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["ok"], false);
    assert_eq!(r.json["target"], "Off");

    // An Ollama nobody listens on.
    let id = use_ollama(&app, &t, "http://127.0.0.1:9").await;
    let r = send(
        &app,
        "POST",
        &format!("/api/ai/providers/{id}/test"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["ok"], false);
    assert_eq!(r.json["target"], "Ollama · test");
    assert!(r.json["error"].as_str().unwrap().contains("provider error"));
    let r = send(
        &app,
        "POST",
        "/api/ai/capabilities/embeddings/test",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["ok"], false);
    assert_eq!(r.json["target"], "Ollama · nomic-embed-text");
}

/// A data folder of its own, with a catalog of tiny models served from files.
fn model_env(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("homy-ai-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let tiny =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../homy-models/tests/fixtures/tiny.onnx");
    std::fs::copy(&tiny, dir.join("tiny.onnx")).unwrap();
    let size = std::fs::metadata(&tiny).unwrap().len();
    let sha = "edb78e3a7d56850be10819287efd02c563fa9146f138a17b6cb7d0a20c5b1b29";
    let model = |id: &str, caps: Value, file: &str, sha: &str| {
        json!({ "id": id, "name": id, "description": "", "capabilities": caps, "license": "MIT",
            "license_url": "", "commercial_use": true, "source": "",
            "files": [{ "name": "m.onnx", "url": file, "sha256": sha, "size": size }] })
    };
    let catalog = json!({ "models": [
        model("tiny-clip", json!(["image_search", "tags", "documents"]), "tiny.onnx", sha),
        model("tiny-faces", json!(["faces"]), "tiny.onnx", sha),
        model("broken", json!(["tags"]), "tiny.onnx", &"0".repeat(64)),
    ]});
    let path = dir.join("catalog.json");
    std::fs::write(&path, catalog.to_string()).unwrap();
    (dir, path)
}

async fn wait_for(app: &axum::Router, t: &str, id: &str, status: &str) -> Value {
    for _ in 0..100 {
        let r = send(app, "GET", "/api/instance/models", Some(t), None).await;
        let m = r.json["models"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == id)
            .unwrap()
            .clone();
        if m["status"] == status {
            return m;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("{id} never became {status}");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn local_models_download_and_serve_capabilities(db: PgPool) {
    let (dir, catalog) = model_env("local");
    let config = test_config(&[
        ("HOMY_DATA_DIR", dir.to_str().unwrap()),
        ("HOMY_MODEL_CATALOG", catalog.to_str().unwrap()),
        ("HOMY_ALLOW_SIGNUP", "true"),
    ]);
    let app = homy_api::app(state(db, config));
    let t = owner(&app).await;

    let r = send(&app, "GET", "/api/instance/models", Some(&t), None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["models"].as_array().unwrap().len(), 3);
    assert_eq!(r.json["models"][0]["status"], "available");

    // Only an installation admin can choose a model that isn't downloaded.
    let pick = json!({"source":"local","model_id":"tiny-clip"});
    let other = register(&app, "other@example.com", None).await;
    let other = other.json["token"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "PUT",
        "/api/ai/capabilities/photo_search",
        Some(&other),
        Some(pick.clone()),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    let r = send(
        &app,
        "PUT",
        "/api/ai/capabilities/faces",
        Some(&t),
        Some(json!({"source":"local","model_id":"tiny-faces"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(cap(&r.json, "faces")["model_id"], "tiny-faces");
    wait_for(&app, &t, "tiny-faces", "ready").await;
    let r = send(
        &app,
        "PUT",
        "/api/instance/models/tiny-clip",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 202, "{:?}", r.json);
    let m = wait_for(&app, &t, "tiny-clip", "ready").await;
    assert_eq!(m["disk_bytes"], m["size"]);
    let r = send(
        &app,
        "POST",
        "/api/instance/models/tiny-clip/test",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["ok"], true, "{:?}", r.json);

    // A checksum mismatch fails and leaves nothing behind.
    send(&app, "PUT", "/api/instance/models/broken", Some(&t), None).await;
    let m = wait_for(&app, &t, "broken", "failed").await;
    assert!(m["error"].as_str().unwrap().contains("checksum"), "{m}");
    assert_eq!(m["disk_bytes"], 0);

    // Households pick downloaded models for what they can do.
    let r = send(
        &app,
        "PUT",
        "/api/ai/capabilities/photo_search",
        Some(&t),
        Some(pick),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(cap(&r.json, "photo_search")["ready"], true);
    assert_eq!(r.json["local_models"][0]["id"], "tiny-clip");
    let r = send(
        &app,
        "PUT",
        "/api/ai/capabilities/faces",
        Some(&t),
        Some(json!({"source":"local","model_id":"tiny-clip"})),
    )
    .await;
    assert_eq!(r.status, 400, "CLIP can't find faces");
    let r = send(
        &app,
        "POST",
        "/api/ai/capabilities/photo_search/test",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["ok"], true, "{:?}", r.json);
    let r = send(&app, "GET", "/api/instance/models", Some(&t), None).await;
    assert_eq!(r.json["models"][0]["households"], 1);

    // Only installation admins manage models.
    let kid = member(&app, &t).await;
    let r = send(
        &app,
        "PUT",
        "/api/instance/models/tiny-faces",
        Some(&kid),
        None,
    )
    .await;
    assert_eq!(r.status, 403);

    // Deleting the model puts what used it back to the simple way.
    let r = send(
        &app,
        "DELETE",
        "/api/instance/models/tiny-clip",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(cap(&r.json, "photo_search")["source"], "simple");
    assert_eq!(r.json["local_models"][0]["status"], "available");
    let m = wait_for(&app, &t, "tiny-clip", "available").await;
    assert_eq!(m["disk_bytes"], 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn default_models_come_by_themselves(db: PgPool) {
    let (dir, catalog) = model_env("defaults");
    let mut c: Value = serde_json::from_str(&std::fs::read_to_string(&catalog).unwrap()).unwrap();
    c["models"][0]["default_for"] = json!(["image_search", "tags"]);
    c["models"].as_array_mut().unwrap().truncate(2);
    std::fs::write(&catalog, c.to_string()).unwrap();
    let state = state(
        db.clone(),
        test_config(&[
            ("HOMY_DATA_DIR", dir.to_str().unwrap()),
            ("HOMY_MODEL_CATALOG", catalog.to_str().unwrap()),
        ]),
    );
    let app = homy_api::app(state.clone());
    let t = owner(&app).await;

    // Until it is here, the default is announced and the simple way stands in.
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    let search = cap(&r.json, "photo_search");
    assert_eq!(search["source"], "local");
    assert_eq!(search["model_id"], "tiny-clip");
    assert_eq!(search["ready"], false);
    assert_eq!(
        cap(&r.json, "faces")["source"],
        "off",
        "no default for faces"
    );
    assert_eq!(cap(&r.json, "photo_documents")["source"], "simple");
    assert_eq!(r.json["local_models"][0]["status"], "available");
    let test = |c: &'static str| {
        let (app, t) = (app.clone(), t.clone());
        async move {
            let path = format!("/api/ai/capabilities/{c}/test");
            send(&app, "POST", &path, Some(&t), None).await.json
        }
    };
    assert_eq!(test("photo_search").await["target"], "Simple");
    assert_eq!(test("photo_tags").await["target"], "Off");

    // The server downloads it, and only it; the library is then analysed with it.
    let models = &state.models;
    assert!(
        homy_core::models::download_defaults(&db, models)
            .await
            .unwrap()
    );
    let m = wait_for(&app, &t, "tiny-clip", "ready").await;
    assert_eq!(m["households"], 1);
    wait_for(&app, &t, "tiny-faces", "available").await;
    let mut queued = 0i64;
    for _ in 0..100 {
        queued = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind = 'photos.analyze'")
            .fetch_one(&db)
            .await
            .unwrap();
        if queued > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(queued, 1);
    assert_eq!(test("photo_tags").await["target"], "tiny-clip");
    assert!(
        !homy_core::models::download_defaults(&db, models)
            .await
            .unwrap()
    );

    // A household's own choice wins.
    let path = "/api/ai/capabilities/photo_tags";
    let r = send(&app, "PUT", path, Some(&t), Some(json!({"source":"off"}))).await;
    assert_eq!(cap(&r.json, "photo_tags")["source"], "off");
    assert_eq!(cap(&r.json, "photo_search")["ready"], true);

    // Deleted by the admin, it stays away until they download it again.
    let path = "/api/instance/models/tiny-clip";
    assert_eq!(send(&app, "DELETE", path, Some(&t), None).await.status, 204);
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(cap(&r.json, "photo_search")["source"], "simple");
    assert!(
        !homy_core::models::download_defaults(&db, models)
            .await
            .unwrap()
    );
    wait_for(&app, &t, "tiny-clip", "available").await;
    assert_eq!(send(&app, "PUT", path, Some(&t), None).await.status, 202);
    wait_for(&app, &t, "tiny-clip", "ready").await;
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(cap(&r.json, "photo_search")["source"], "local");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn migrated_keys_are_sealed_on_start(db: PgPool) {
    let app = test_app(db.clone());
    let t = owner(&app).await;
    let hid: uuid::Uuid = sqlx::query_scalar("SELECT id FROM households LIMIT 1")
        .fetch_one(&db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO ai_providers (id, household_id, kind, name, model, legacy_key)
         VALUES (gen_random_uuid(), $1, 'claude', 'Claude', 'claude-opus-5-5', 'sk-old')",
    )
    .bind(hid)
    .execute(&db)
    .await
    .unwrap();
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(r.json["providers"][0]["has_api_key"], true);

    let key = homy_core::secret::ServerKey::from_bytes([42; 32]);
    homy_core::ai::seal_legacy_keys(&db, &key).await.unwrap();
    let (sealed, legacy): (Option<Vec<u8>>, Option<String>) =
        sqlx::query_as("SELECT api_key, legacy_key FROM ai_providers")
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(legacy.is_none());
    assert_eq!(key.open(&sealed.unwrap()).unwrap(), b"sk-old");
}
