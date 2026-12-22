mod common;
use common::{send, test_app};
use sqlx::PgPool;

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn health_is_ok(db: PgPool) {
    let app = test_app(db);
    let r = send(&app, "GET", "/api/health", None, None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["status"], "ok");
    assert_eq!(r.json["database"], "ok");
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
