#![allow(dead_code)]
pub mod fake_imap;
pub mod fake_smtp;
use axum::{Router, body::Body, http::Request};
use homy_api::{app, config::Config, state::AppState};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::PgPool;
use std::sync::Arc;
use tower::ServiceExt;

pub fn test_config(extra: &[(&str, &str)]) -> Config {
    let extra: Vec<(String, String)> = extra
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Config::from_lookup(move |k| {
        if let Some((_, v)) = extra.iter().find(|(key, _)| key == k) {
            return Some(v.clone());
        }
        match k {
            "DATABASE_URL" => Some("postgres://unused".into()),
            "HOMY_DATA_DIR" => Some(std::env::temp_dir().join("homy-test").display().to_string()),
            _ => None,
        }
    })
    .unwrap()
}

pub fn test_app(db: PgPool) -> Router {
    app(state(db, test_config(&[])))
}

/// App plus its state (shared storage) so tests can run the job worker.
pub fn test_app_with_state(db: PgPool, extra: &[(&str, &str)]) -> (Router, AppState) {
    let s = state(db, test_config(extra));
    (app(s.clone()), s)
}

/// Send a raw request; returns status, content-type and body bytes.
pub async fn send_raw(app: &Router, req: Request<Body>) -> (u16, String, Vec<u8>) {
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status().as_u16();
    let ct = resp
        .headers()
        .get("content-type")
        .map(|v| v.to_str().unwrap().to_string())
        .unwrap_or_default();
    let bytes = resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    (status, ct, bytes)
}

pub fn state(db: PgPool, mut config: Config) -> AppState {
    let key = homy_core::secret::ServerKey::from_bytes([42; 32]);
    config.ai.key = Some(key.clone());
    let models = homy_core::models::Models::new(
        &config.data_dir,
        config.model_catalog.as_deref(),
        config.llama_server.as_deref(),
    )
    .unwrap();
    let storage = homy_core::Stores::new(
        homy_storage::Storage::memory(),
        key,
        config.data_dir.clone(),
        config.storage_roots.clone(),
    );
    let remote = Arc::new(homy_api::remote::Remote::new(
        config.remote.clone(),
        config.data_dir.clone(),
    ));
    AppState {
        db,
        config: Arc::new(config),
        storage,
        models: Arc::new(models),
        remote,
        logs: homy_logs::Logs::off(),
    }
}

/// App plus its state, keeping logs like a real server. Call `state.logs.flush()` before
/// reading them.
pub fn test_app_with_logs(db: PgPool, extra: &[(&str, &str)]) -> (Router, AppState) {
    static CAPTURE: std::sync::Once = std::sync::Once::new();
    CAPTURE.call_once(|| {
        use tracing_subscriber::prelude::*;
        let _ = tracing_subscriber::registry()
            .with(homy_logs::Capture)
            .try_init();
        homy_logs::catch_panics();
    });
    let mut s = state(db.clone(), test_config(extra));
    s.logs = homy_logs::Logs::new();
    s.logs.start(db);
    (app(s.clone()), s)
}

/// Run every queued job now, delayed ones included, until none is left (or `limit` runs). Jobs
/// that failed more often run later, so one that keeps failing can't crowd out the others.
pub async fn drain(state: &AppState, limit: usize) -> usize {
    let worker = homy_api::worker::worker(state);
    let mut runs = 0;
    while runs < limit {
        sqlx::query(
            "UPDATE jobs SET run_at = now() - interval '1 hour' + attempts * interval '1 millisecond'
             WHERE status = 'queued'",
        )
        .execute(&state.db)
        .await
        .unwrap();
        if !worker.run_once().await.unwrap() {
            break;
        }
        runs += 1;
    }
    runs
}

pub struct TestResponse {
    pub status: u16,
    pub json: Value,
}

pub async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> TestResponse {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    let req = match body {
        Some(b) => req
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&b).unwrap())),
        None => req.body(Body::empty()),
    }
    .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status().as_u16();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    TestResponse { status, json }
}

/// Register a user and return their session token.
pub async fn register(app: &Router, email: &str, invite: Option<&str>) -> TestResponse {
    let mut body = serde_json::json!({
        "email": email, "name": email.split('@').next().unwrap(), "password": "correct horse battery",
        "household_name": "Test home"
    });
    if let Some(code) = invite {
        body["invite_code"] = code.into();
    }
    send(app, "POST", "/api/auth/register", None, Some(body)).await
}

/// Register the first user of a fresh database; returns their token.
pub async fn owner(app: &Router) -> String {
    let r = register(app, "owner@example.com", None).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["token"].as_str().unwrap().to_string()
}

/// Register an Ollama provider at `url` (model "test") and use it for chat and embeddings, like a
/// household that chose Ollama. Returns the provider id.
#[allow(dead_code)]
pub async fn use_ollama(app: &Router, token: &str, url: &str) -> String {
    let r = send(
        app,
        "POST",
        "/api/ai/providers",
        Some(token),
        Some(serde_json::json!({"kind": "ollama", "base_url": url, "model": "test"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let id = r.json["id"].as_str().unwrap().to_string();
    for cap in ["chat", "document_reading", "sorting", "embeddings"] {
        let r = send(
            app,
            "PUT",
            &format!("/api/ai/capabilities/{cap}"),
            Some(token),
            Some(serde_json::json!({"source": "provider", "provider_id": id})),
        )
        .await;
        assert_eq!(r.status, 200, "{:?}", r.json);
    }
    id
}

/// Accept this member's documents without them from this confidence (`None`: never).
pub async fn accept_from(app: &Router, token: &str, from: Option<u8>) {
    let body = serde_json::json!({ "accept_from": from });
    let r = send(app, "PUT", "/api/inbox/settings", Some(token), Some(body)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

/// Turn chat and embeddings off for the household.
#[allow(dead_code)]
pub async fn ai_off(app: &Router, token: &str) {
    for (cap, source) in [
        ("chat", "off"),
        ("document_reading", "simple"),
        ("sorting", "simple"),
        ("embeddings", "simple"),
    ] {
        let r = send(
            app,
            "PUT",
            &format!("/api/ai/capabilities/{cap}"),
            Some(token),
            Some(serde_json::json!({"source": source})),
        )
        .await;
        assert_eq!(r.status, 200, "{:?}", r.json);
    }
}

/// Whose personal space `item` (anything with a `space_id`) is in, as `token` sees it: the
/// member's id, or `null` for the Family space (and shared spaces).
pub async fn owner_of(app: &Router, token: &str, item: &Value) -> Value {
    let spaces = send(app, "GET", "/api/spaces", Some(token), None).await;
    assert_eq!(spaces.status, 200, "{:?}", spaces.json);
    spaces
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == item["space_id"])
        .unwrap_or_else(|| panic!("space of {item:?} not visible"))["owner_user_id"]
        .clone()
}

/// The id of the Family space, as `token` sees it.
pub async fn family_space(app: &Router, token: &str) -> Value {
    let spaces = send(app, "GET", "/api/spaces", Some(token), None).await;
    spaces
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["kind"] == "family")
        .expect("a Family space")["id"]
        .clone()
}
