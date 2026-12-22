mod common;
use common::*;
use serde_json::json;
use sqlx::PgPool;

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

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn defaults_without_server_key(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let r = send(&app, "GET", "/api/ai/settings", Some(&t), None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["provider"], serde_json::Value::Null);
    assert_eq!(r.json["effective"]["provider"], "claude");
    assert_eq!(r.json["effective"]["model"], "claude-opus-5-5");
    assert_eq!(r.json["effective"]["ready"], false);
    assert_eq!(r.json["server_has_api_key"], false);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn api_key_is_write_only(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let body = json!({"provider":"claude","model":"claude-sonnet-5-5","api_key":"sk-ant-secret"});
    let r = send(&app, "PUT", "/api/ai/settings", Some(&t), Some(body)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["has_api_key"], true);
    assert_eq!(r.json["effective"]["model"], "claude-sonnet-5-5");
    assert_eq!(r.json["effective"]["ready"], true);
    assert!(!r.json.to_string().contains("sk-ant-secret"));

    // omitting the key keeps it
    let r = send(
        &app,
        "PUT",
        "/api/ai/settings",
        Some(&t),
        Some(json!({"provider":"claude"})),
    )
    .await;
    assert_eq!(r.json["has_api_key"], true);
    assert_eq!(r.json["effective"]["model"], "claude-opus-5-5");

    // members see it but without the key
    let kid = member(&app, &t).await;
    let r = send(&app, "GET", "/api/ai/settings", Some(&kid), None).await;
    assert_eq!(r.status, 200);
    assert!(!r.json.to_string().contains("sk-ant-secret"));

    // empty string clears it
    let r = send(
        &app,
        "PUT",
        "/api/ai/settings",
        Some(&t),
        Some(json!({"api_key":""})),
    )
    .await;
    assert_eq!(r.json["has_api_key"], false);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn members_cannot_update_or_test(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let kid = member(&app, &t).await;
    let r = send(
        &app,
        "PUT",
        "/api/ai/settings",
        Some(&kid),
        Some(json!({"provider":"off"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(&app, "POST", "/api/ai/test", Some(&kid), None).await;
    assert_eq!(r.status, 403);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn test_reports_not_configured_when_off(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    send(
        &app,
        "PUT",
        "/api/ai/settings",
        Some(&t),
        Some(json!({"provider":"off"})),
    )
    .await;
    let r = send(&app, "POST", "/api/ai/test", Some(&t), None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["ok"], false);
    assert_eq!(r.json["provider"], "off");
    assert!(r.json["error"].as_str().unwrap().contains("not configured"));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn rejects_bad_ollama_url(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let body = json!({"provider":"ollama","ollama_url":"gpu:11434"});
    let r = send(&app, "PUT", "/api/ai/settings", Some(&t), Some(body)).await;
    assert_eq!(r.status, 400);
}
