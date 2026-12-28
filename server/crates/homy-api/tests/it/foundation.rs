use crate::common;
use common::{send, test_app};
use sqlx::PgPool;

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn health_is_ok(db: PgPool) {
    let app = test_app(db);
    let r = send(&app, "GET", "/api/health", None, None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["status"], "ok");
    assert_eq!(r.json["database"], "ok");
    // An app knows it is Homy; the computer's name isn't told to whoever asks.
    assert_eq!(r.json["app"], "homy");
    assert!(r.json["name"].is_null());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn unknown_route_is_json_404(db: PgPool) {
    let app = test_app(db);
    let r = send(&app, "GET", "/api/nope", None, None).await;
    assert_eq!(r.status, 404);
    assert_eq!(r.json["error"]["code"], "not_found");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn openapi_lists_health(db: PgPool) {
    let app = test_app(db);
    let r = send(&app, "GET", "/api/openapi.json", None, None).await;
    assert_eq!(r.status, 200);
    assert!(r.json["openapi"].as_str().unwrap().starts_with("3.1"));
    assert!(r.json["paths"]["/api/health"].is_object());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn serves_the_web_app_with_spa_fallback(db: PgPool) {
    use axum::{body::Body, http::Request};
    let dir = std::env::temp_dir().join(format!("homy-web-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    std::fs::write(dir.join("index.html"), "<!doctype html><title>Homy</title>").unwrap();
    std::fs::write(dir.join("assets/app-abc123.js"), "console.log(1)").unwrap();
    let (app, _) = common::test_app_with_state(db, &[("HOMY_WEB_DIR", dir.to_str().unwrap())]);

    let get = |uri: &str| Request::get(uri).body(Body::empty()).unwrap();
    let (status, ct, body) = common::send_raw(&app, get("/")).await;
    assert_eq!((status, ct.starts_with("text/html")), (200, true));
    assert!(String::from_utf8_lossy(&body).contains("<title>Homy</title>"));
    // Client-side routes get index.html.
    let (status, _, body) = common::send_raw(&app, get("/settings")).await;
    assert_eq!(status, 200);
    assert!(String::from_utf8_lossy(&body).contains("Homy"));
    let resp = tower::ServiceExt::oneshot(app.clone(), get("/assets/app-abc123.js"))
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    assert_eq!(
        resp.headers()["cache-control"],
        "public, max-age=31536000, immutable"
    );
    // The API keeps JSON 404s.
    let r = send(&app, "GET", "/api/nope", None, None).await;
    assert_eq!(r.json["error"]["code"], "not_found");
    let r = send(&app, "GET", "/api/health", None, None).await;
    assert_eq!(r.status, 200);
    std::fs::remove_dir_all(dir).ok();
}
