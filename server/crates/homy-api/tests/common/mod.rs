#![allow(dead_code)]
use axum::{Router, body::Body, http::Request};
use homy_api::{app, config::Config, state::AppState};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::PgPool;
use std::sync::Arc;
use tower::ServiceExt;

pub fn test_app(db: PgPool) -> Router {
    let config = Config::from_lookup(|k| match k {
        "DATABASE_URL" => Some("postgres://unused".into()),
        "HOMY_DATA_DIR" => Some(std::env::temp_dir().join("homy-test").display().to_string()),
        _ => None,
    })
    .unwrap();
    app(AppState {
        db,
        config: Arc::new(config),
    })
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
