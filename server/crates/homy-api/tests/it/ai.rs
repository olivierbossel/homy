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
    // What a local model can do starts with one, ready once downloaded; the rest works without AI.
    for (c, source) in [
        ("photo_vision", "local"),
        ("faces", "local"),
        ("photo_captions", "simple"),
        ("photo_quality", "simple"),
        ("document_text", "local"),
        ("document_reading", "simple"),
        ("embeddings", "local"),
        ("sorting", "simple"),
        ("chat", "off"),
    ] {
        assert_eq!(cap(&r.json, c)["source"], source, "{c}");
        assert_eq!(cap(&r.json, c)["ready"], source == "simple", "{c}");
    }
    assert_eq!(
        cap(&r.json, "faces")["sources"],
        json!(["simple", "local", "off"])
    );
    assert_eq!(cap(&r.json, "faces")["recommended"], Value::Null);
    assert_eq!(cap(&r.json, "sorting")["recommended"]["kind"], "claude");
    assert_eq!(
        cap(&r.json, "photo_vision")["default_model"],
        "tinyclip-vit-8m-16"
    );
    // Nothing to choose where the server has no service of its own.
    assert_eq!(cap(&r.json, "chat")["server_ready"], false);
    let path = "/api/ai/capabilities/chat";
    let body = json!({"source":"default"});
    assert_eq!(
        send(&app, "PUT", path, Some(&t), Some(body)).await.status,
        400
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_operators_service_does_words_until_the_household_chooses(db: PgPool) {
    let (app, _) = test_app_with_state(
        db,
        &[("HOMY_AI_PROVIDER", "claude"), ("ANTHROPIC_API_KEY", "sk")],
    );
    let t = owner(&app).await;
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    for (c, source) in [
        ("chat", "default"),
        ("document_reading", "default"),
        ("sorting", "default"),
        ("embeddings", "local"),
        ("photo_vision", "local"),
        ("photo_captions", "simple"),
        ("document_text", "local"),
    ] {
        assert_eq!(cap(&r.json, c)["source"], source, "{c}");
    }
    let path = "/api/ai/capabilities/sorting";
    let body = json!({"source":"simple"});
    let r = send(&app, "PUT", path, Some(&t), Some(body)).await;
    assert_eq!(cap(&r.json, "sorting")["source"], "simple");
    assert_eq!(cap(&r.json, "chat")["source"], "default");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_use_can_take_another_model_of_the_service(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let id = use_ollama(&app, &t, "http://127.0.0.1:9").await;
    let path = "/api/ai/capabilities/sorting";
    let body = json!({"source":"provider","provider_id":id,"provider_model":"small"});
    let r = send(&app, "PUT", path, Some(&t), Some(body)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(cap(&r.json, "sorting")["provider_model"], "small");
    let test = format!("{path}/test");
    let r = send(&app, "POST", &test, Some(&t), None).await;
    assert_eq!(r.json["target"], "Ollama · small");
    let r = send(
        &app,
        "POST",
        "/api/ai/capabilities/chat/test",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["target"], "Ollama · test");
    // Another service has other models.
    let uri = format!("/api/ai/providers/{id}");
    let body = json!({"kind":"compatible","base_url":"http://127.0.0.1:9/v1","model":"m"});
    let r = send(&app, "PUT", &uri, Some(&t), Some(body)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(cap(&r.json, "sorting")["source"], "provider");
    assert_eq!(cap(&r.json, "sorting")["provider_model"], Value::Null);
}

/// Settings from before the categories keep doing what they did.
/// A new default face model never changes the model under a household's faces.
#[sqlx::test(migrations = false)]
async fn households_with_faces_keep_their_model(db: PgPool) {
    for m in homy_db::MIGRATOR.iter().filter(|m| m.version < 161) {
        sqlx::raw_sql(&m.sql).execute(&db).await.unwrap();
    }
    // Faces without their photos are enough here.
    sqlx::raw_sql("ALTER TABLE photo_faces DROP CONSTRAINT photo_faces_photo_id_fkey")
        .execute(&db)
        .await
        .unwrap();
    let run = async || {
        let migration = homy_db::MIGRATOR.iter().find(|m| m.version == 161);
        sqlx::raw_sql(&migration.unwrap().sql)
            .execute(&db)
            .await
            .unwrap();
    };
    let household = async |sql: &str| {
        let h = uuid::Uuid::new_v4();
        sqlx::query("INSERT INTO households (id, name) VALUES ($1, 'h')")
            .bind(h)
            .execute(&db)
            .await
            .unwrap();
        if !sql.is_empty() {
            sqlx::query(sql).bind(h).execute(&db).await.unwrap();
        }
        h
    };
    let choice = async |h: uuid::Uuid| -> Option<(String, Option<String>)> {
        sqlx::query_as(
            "SELECT source, model_id FROM ai_capabilities
             WHERE household_id = $1 AND capability = 'faces'",
        )
        .bind(h)
        .fetch_optional(&db)
        .await
        .unwrap()
    };
    let face = "INSERT INTO photo_faces (id, household_id, photo_id, model, box, score, embedding)
                VALUES (gen_random_uuid(), $1, gen_random_uuid(), 'faces-buffalo-s',
                        '{0,0,1,1}', 1, '[1,0]')";
    let small = Some(("local".to_string(), Some("faces-buffalo-s".to_string())));

    // The admin deleted the default: no face model comes back, and nobody is tied to it.
    sqlx::raw_sql("INSERT INTO ai_models (id, status) VALUES ('faces-buffalo-s', 'removed')")
        .execute(&db)
        .await
        .unwrap();
    let faces = household(face).await;
    run().await;
    assert_eq!(choice(faces).await, None);
    let removed = homy_core::models::removed(&db).await.unwrap();
    assert!(
        removed.contains(&"faces-buffalo-l".to_string()),
        "{removed:?}"
    );

    sqlx::raw_sql("DELETE FROM ai_models")
        .execute(&db)
        .await
        .unwrap();
    let new = household("").await;
    let opted_out = household(
        "INSERT INTO people (id, household_id, opted_out, signature, signature_model)
         VALUES (gen_random_uuid(), $1, true, '[1,0]', 'faces-buffalo-s')",
    )
    .await;
    let off = household(
        "INSERT INTO ai_capabilities (household_id, capability, source) VALUES ($1, 'faces', 'off')",
    )
    .await;
    sqlx::query(face).bind(off).execute(&db).await.unwrap();
    run().await;
    assert_eq!(choice(new).await, None, "the default, whatever it is");
    assert_eq!(choice(faces).await, small);
    assert_eq!(choice(opted_out).await, small);
    assert_eq!(choice(off).await, Some(("off".into(), None)));
    assert!(homy_core::models::removed(&db).await.unwrap().is_empty());
}

#[sqlx::test(migrations = false)]
async fn settings_by_category_migrate(db: PgPool) {
    let mut before = homy_db::MIGRATOR.iter().filter(|m| m.version < 151);
    let migration = homy_db::MIGRATOR.iter().find(|m| m.version == 151).unwrap();
    for m in before.by_ref() {
        sqlx::raw_sql(&m.sql).execute(&db).await.unwrap();
    }
    let mut ids = Vec::new();
    for (i, rows) in [
        // Everything with one provider, the old way to say so.
        vec![
            ("chat", "provider"),
            ("photo_tags", "provider"),
            ("document_text", "provider"),
        ],
        vec![
            ("chat", "off"),
            ("embeddings", "off"),
            ("photo_tags", "off"),
        ],
        vec![
            ("photo_tags", "off"),
            ("photo_search", "off"),
            ("photo_documents", "off"),
        ],
        vec![
            ("photo_search", "local"),
            ("photo_documents", "off"),
            ("document_text", "off"),
        ],
    ]
    .into_iter()
    .enumerate()
    {
        let (h, p) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
        sqlx::query("INSERT INTO households (id, name) VALUES ($1, $2)")
            .bind(h)
            .bind(format!("h{i}"))
            .execute(&db)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO ai_providers (id, household_id, kind, name, model)
             VALUES ($1, $2, 'claude', 'Claude', 'm')",
        )
        .bind(p)
        .bind(h)
        .execute(&db)
        .await
        .unwrap();
        for (cap, source) in rows {
            sqlx::query(
                "INSERT INTO ai_capabilities (household_id, capability, source, provider_id, model_id)
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(h)
            .bind(cap)
            .bind(source)
            .bind((source == "provider").then_some(p))
            .bind((source == "local").then_some("clip"))
            .execute(&db)
            .await
            .unwrap();
        }
        ids.push(h);
    }
    sqlx::raw_sql(&migration.sql).execute(&db).await.unwrap();
    let after = async |h: uuid::Uuid| {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT capability, source FROM ai_capabilities WHERE household_id = $1
             ORDER BY capability",
        )
        .bind(h)
        .fetch_all(&db)
        .await
        .unwrap();
        let settings: Option<Value> = sqlx::query_scalar(
            "SELECT settings FROM app_settings WHERE household_id = $1 AND app = 'photos'",
        )
        .bind(h)
        .fetch_optional(&db)
        .await
        .unwrap();
        let rows: Vec<String> = rows.iter().map(|(c, s)| format!("{c}={s}")).collect();
        (rows.join(" "), settings.unwrap_or(Value::Null))
    };
    assert_eq!(
        after(ids[0]).await,
        (
            "chat=provider document_reading=provider document_text=simple \
             photo_vision=provider sorting=provider"
                .into(),
            Value::Null
        )
    );
    assert_eq!(
        after(ids[1]).await,
        (
            "chat=off document_reading=simple embeddings=simple sorting=simple".into(),
            json!({"tags": false})
        )
    );
    assert_eq!(
        after(ids[2]).await,
        ("photo_vision=off".into(), Value::Null)
    );
    assert_eq!(
        after(ids[3]).await,
        (
            "document_text=off photo_vision=local".into(),
            json!({"documents": false})
        )
    );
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

    // Deleting the provider puts chat back on its default: none here.
    let r = send(&app, "DELETE", &uri, Some(&t), None).await;
    assert_eq!(r.status, 204);
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(cap(&r.json, "chat")["source"], "off");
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
        ("embeddings", json!({"source":"provider","provider_id":id})),
        ("photo_vision", json!({"source":"default"})),
        ("sorting", json!({"source":"off"})),
        (
            "photo_quality",
            json!({"source":"provider","provider_id":id}),
        ),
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
    assert_eq!(
        cap(&r.json, "embeddings")["source"],
        "local",
        "back to its default"
    );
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
        "/api/ai/capabilities/photo_vision",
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
        "/api/ai/capabilities/photo_vision",
        Some(&t),
        Some(pick),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(cap(&r.json, "photo_vision")["ready"], true);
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
        "/api/ai/capabilities/photo_vision/test",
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
    assert_eq!(cap(&r.json, "photo_vision")["source"], "simple");
    assert_eq!(r.json["local_models"][0]["status"], "available");
    let m = wait_for(&app, &t, "tiny-clip", "available").await;
    assert_eq!(m["disk_bytes"], 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn default_models_come_by_themselves(db: PgPool) {
    let (dir, catalog) = model_env("defaults");
    let mut c: Value = serde_json::from_str(&std::fs::read_to_string(&catalog).unwrap()).unwrap();
    c["models"][0]["capabilities"] = json!(["image_search", "tags"]);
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
    let search = cap(&r.json, "photo_vision");
    assert_eq!(search["source"], "local");
    assert_eq!(search["model_id"], "tiny-clip");
    assert_eq!(search["ready"], false);
    assert_eq!(
        cap(&r.json, "faces")["source"],
        "simple",
        "no default for faces"
    );
    assert_eq!(r.json["local_models"][0]["status"], "available");
    let test = |c: &'static str| {
        let (app, t) = (app.clone(), t.clone());
        async move {
            let path = format!("/api/ai/capabilities/{c}/test");
            send(&app, "POST", &path, Some(&t), None).await.json
        }
    };
    assert_eq!(test("photo_vision").await["target"], "Simple");
    // Tags wait for a model; documents don't need one.
    let on = |app: &axum::Router| {
        let (app, t) = (app.clone(), t.clone());
        async move {
            let r = send(&app, "GET", "/api/photos/analysis", Some(&t), None).await;
            r.json["on"].clone()
        }
    };
    assert_eq!(on(&app).await, json!(["photo_documents"]));

    // The server downloads it, and only it; the library is then analysed with it.
    let models = &state.models;
    assert!(
        homy_core::models::download_defaults(&db, models, &state.config.ai)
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
    assert_eq!(test("photo_vision").await["target"], "tiny-clip");
    // It can't tell documents: those stay with the simple way.
    let all = json!(["photo_search", "photo_tags", "photo_documents"]);
    assert_eq!(on(&app).await, all);
    assert!(
        !homy_core::models::download_defaults(&db, models, &state.config.ai)
            .await
            .unwrap()
    );

    // A household's own choice wins.
    let path = "/api/ai/capabilities/photo_vision";
    let r = send(&app, "PUT", path, Some(&t), Some(json!({"source":"off"}))).await;
    assert_eq!(cap(&r.json, "photo_vision")["source"], "off");
    assert_eq!(on(&app).await, json!([]));
    sqlx::query("DELETE FROM ai_capabilities")
        .execute(&db)
        .await
        .unwrap();

    // Deleted by the admin, it stays away until they download it again.
    let path = "/api/instance/models/tiny-clip";
    assert_eq!(send(&app, "DELETE", path, Some(&t), None).await.status, 204);
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(cap(&r.json, "photo_vision")["source"], "simple");
    assert!(
        !homy_core::models::download_defaults(&db, models, &state.config.ai)
            .await
            .unwrap()
    );
    wait_for(&app, &t, "tiny-clip", "available").await;
    assert_eq!(send(&app, "PUT", path, Some(&t), None).await.status, 202);
    wait_for(&app, &t, "tiny-clip", "ready").await;
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(cap(&r.json, "photo_vision")["source"], "local");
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

/// A fake Ollama: model `ocr` transcribes, model `reader` classifies. Returns its URL and what
/// each request was: the model, and whether it had an image.
async fn ocr_and_reader() -> (
    String,
    std::sync::Arc<std::sync::Mutex<Vec<(String, bool)>>>,
) {
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = seen.clone();
    let app = axum::Router::new().route(
        "/api/chat",
        axum::routing::post(move |axum::Json(body): axum::Json<Value>| {
            let model = body["model"].as_str().unwrap().to_string();
            let image = body.to_string().contains("\"images\":[\"");
            log.lock().unwrap().push((model.clone(), image));
            let answer = if model == "ocr" {
                json!({"text": "Electricity bill for the flat, 84.50 francs, due at the end of March."})
            } else {
                json!({
                    "kind": "letter", "title": "Electricity", "issuer": "Power Co", "date": "",
                    "tags": [], "summary": "", "text": "", "confidence": 0.9, "people": [],
                    "folder": "", "money": { "payee": "", "amount": 0, "currency": "",
                        "due_date": "", "reference": "", "iban": "" }
                })
            };
            async move {
                axum::Json(json!({ "message": { "content": answer.to_string() },
                    "done_reason": "stop" }))
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, seen)
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_service_chosen_for_scans_reads_their_text(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let (url, seen) = ocr_and_reader().await;
    let id = use_ollama(&app, &t, &url).await;
    for (c, model) in [("document_text", "ocr"), ("document_reading", "reader")] {
        let path = format!("/api/ai/capabilities/{c}");
        let body = json!({"source":"provider","provider_id":id,"provider_model":model});
        let r = send(&app, "PUT", &path, Some(&t), Some(body)).await;
        assert_eq!(r.status, 200, "{:?}", r.json);
    }
    let path = "/api/ai/capabilities/embeddings";
    let body = json!({"source":"simple"});
    send(&app, "PUT", path, Some(&t), Some(body)).await;

    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(40, 40)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let upload = async |name: &str| {
        let mut body = format!(
            "--b\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
             Content-Type: image/png\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice(png.get_ref());
        body.extend_from_slice(format!("{name}\r\n--b--\r\n").as_bytes());
        let req = axum::http::Request::post("/api/documents")
            .header("authorization", format!("Bearer {t}"))
            .header("content-type", "multipart/form-data; boundary=b")
            .body(axum::body::Body::from(body))
            .unwrap();
        assert_eq!(send_raw(&app, req).await.0, 201);
        let worker = homy_api::worker::worker(&state);
        while worker.run_once().await.unwrap() {}
        std::mem::take(&mut *seen.lock().unwrap())
    };
    // One reads the image, the other only gets its text. It counts as one document read.
    let calls = upload("bill.png").await;
    assert_eq!(calls, [("ocr".into(), true), ("reader".into(), false)]);
    let text: String = sqlx::query_scalar("SELECT content_text FROM documents")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(text.contains("84.50 francs"), "{text}");
    let scans: i32 = sqlx::query_scalar("SELECT calls FROM ai_usage WHERE kind = 'scan'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(scans, 1);

    // The same service for both reads the file once.
    let path = "/api/ai/capabilities/document_text";
    let body = json!({"source":"provider","provider_id":id,"provider_model":"reader"});
    send(&app, "PUT", path, Some(&t), Some(body)).await;
    assert_eq!(upload("two.png").await, [("reader".into(), true)]);
}
