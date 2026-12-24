use crate::common;
use common::{owner, register, send, test_app};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn first_user_creates_household(db: PgPool) {
    let app = test_app(db);
    let token = owner(&app).await;
    let me = send(&app, "GET", "/api/me", Some(&token), None).await;
    assert_eq!(me.status, 200);
    assert_eq!(me.json["households"][0]["name"], "Test home");
    assert_eq!(me.json["role"], "owner");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn signup_closed_after_first_user(db: PgPool) {
    let app = test_app(db);
    owner(&app).await;
    let r = register(&app, "other@example.com", None).await;
    assert_eq!(r.status, 403);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn duplicate_email_conflicts(db: PgPool) {
    let app = test_app(db);
    let token = owner(&app).await;
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&token),
        Some(json!({"role":"member"})),
    )
    .await;
    let r = register(&app, "OWNER@example.com", inv.json["code"].as_str()).await;
    assert_eq!(r.status, 409);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn short_password_rejected(db: PgPool) {
    let app = test_app(db);
    let r = send(
        &app,
        "POST",
        "/api/auth/register",
        None,
        Some(json!({"email":"a@b.c","name":"A","password":"short"})),
    )
    .await;
    assert_eq!(r.status, 400);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn min_password_length_is_configurable(db: PgPool) {
    // The development data lowers it (HOMY_MIN_PASSWORD_LENGTH=4) for its short passwords.
    let (app, _) = common::test_app_with_state(db, &[("HOMY_MIN_PASSWORD_LENGTH", "4")]);
    let body = |password: &str| Some(json!({"email":"a@b.c","name":"A","password":password}));
    let r = send(&app, "POST", "/api/auth/register", None, body("abc")).await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    assert!(r.json.to_string().contains("at least 4"), "{:?}", r.json);
    let r = send(&app, "POST", "/api/auth/register", None, body("f4nny")).await;
    assert_eq!(r.status, 201, "{:?}", r.json);

    // Under 4 is refused as a setting.
    let bad =
        std::panic::catch_unwind(|| common::test_config(&[("HOMY_MIN_PASSWORD_LENGTH", "2")]));
    assert!(bad.is_err());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn login_and_logout(db: PgPool) {
    let app = test_app(db);
    owner(&app).await;
    let bad = send(
        &app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({"email":"owner@example.com","password":"nope nope nope"})),
    )
    .await;
    assert_eq!(bad.status, 401);
    assert_eq!(bad.json["error"]["code"], "unauthorized");

    let ok = send(
        &app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({"email":"Owner@Example.com","password":"correct horse battery"})),
    )
    .await;
    assert_eq!(ok.status, 200);
    let token = ok.json["token"].as_str().unwrap();
    assert_eq!(
        send(&app, "POST", "/api/auth/logout", Some(token), None)
            .await
            .status,
        204
    );
    assert_eq!(
        send(&app, "GET", "/api/me", Some(token), None).await.status,
        401
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn requires_token(db: PgPool) {
    let app = test_app(db);
    assert_eq!(send(&app, "GET", "/api/me", None, None).await.status, 401);
    assert_eq!(
        send(&app, "GET", "/api/me", Some("hs_garbage"), None)
            .await
            .status,
        401
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn foreign_household_header_forbidden(db: PgPool) {
    let app = test_app(db);
    let token = owner(&app).await;
    let req = axum::http::Request::builder()
        .uri("/api/me")
        .header("authorization", format!("Bearer {token}"))
        .header("x-household-id", uuid::Uuid::now_v7().to_string())
        .body(axum::body::Body::empty())
        .unwrap();
    use tower::ServiceExt;
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), 403);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn api_tokens_work_and_revoke(db: PgPool) {
    let app = test_app(db);
    let token = owner(&app).await;
    let created = send(
        &app,
        "POST",
        "/api/tokens",
        Some(&token),
        Some(json!({"name":"openclaw"})),
    )
    .await;
    assert_eq!(created.status, 201);
    let secret = created.json["secret"].as_str().unwrap().to_string();
    assert!(secret.starts_with("hk_"));

    let me = send(&app, "GET", "/api/me", Some(&secret), None).await;
    assert_eq!(me.status, 200);

    let list = send(&app, "GET", "/api/tokens", Some(&token), None).await;
    assert_eq!(list.json.as_array().unwrap().len(), 1);
    assert!(list.json[0].get("secret").is_none());
    assert!(!list.json[0]["last_used_at"].is_null());

    let id = created.json["id"].as_str().unwrap();
    assert_eq!(
        send(
            &app,
            "DELETE",
            &format!("/api/tokens/{id}"),
            Some(&token),
            None
        )
        .await
        .status,
        204
    );
    assert_eq!(
        send(&app, "GET", "/api/me", Some(&secret), None)
            .await
            .status,
        401
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn invites_join_once(db: PgPool) {
    let app = test_app(db);
    let token = owner(&app).await;
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&token),
        Some(json!({"role":"member"})),
    )
    .await;
    assert_eq!(inv.status, 201);
    let code = inv.json["code"].as_str().unwrap();

    let joined = register(&app, "kid@example.com", Some(code)).await;
    assert_eq!(joined.status, 201);
    let kid = joined.json["token"].as_str().unwrap();
    let me = send(&app, "GET", "/api/me", Some(kid), None).await;
    assert_eq!(me.json["households"].as_array().unwrap().len(), 1);
    assert_eq!(me.json["households"][0]["name"], "Test home");
    assert_eq!(me.json["role"], "member");

    let again = register(&app, "other@example.com", Some(code)).await;
    assert_eq!(again.status, 400);

    // member cannot rename or invite
    let r = send(
        &app,
        "PATCH",
        "/api/households/current",
        Some(kid),
        Some(json!({"name":"Mine"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(kid),
        Some(json!({"role":"member"})),
    )
    .await;
    assert_eq!(r.status, 403);

    // owner can rename and set currency
    let r = send(
        &app,
        "PATCH",
        "/api/households/current",
        Some(&token),
        Some(json!({"name":"Casa","currency":"eur"})),
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["currency"], "EUR");

    let members = send(
        &app,
        "GET",
        "/api/households/current/members",
        Some(kid),
        None,
    )
    .await;
    assert_eq!(members.json.as_array().unwrap().len(), 2);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn last_owner_protected(db: PgPool) {
    let app = test_app(db);
    let token = owner(&app).await;
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&token),
        Some(json!({"role":"admin"})),
    )
    .await;
    let admin = register(&app, "admin@example.com", inv.json["code"].as_str()).await;
    let admin = admin.json["token"].as_str().unwrap();
    let me = send(&app, "GET", "/api/me", Some(&token), None).await;
    let owner_id = me.json["user"]["id"].as_str().unwrap();

    let r = send(
        &app,
        "DELETE",
        &format!("/api/households/current/members/{owner_id}"),
        Some(admin),
        None,
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/households/current/members/{owner_id}"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(r.status, 400);
    let r = send(
        &app,
        "PATCH",
        &format!("/api/households/current/members/{owner_id}"),
        Some(&token),
        Some(json!({"role":"member"})),
    )
    .await;
    assert_eq!(r.status, 400);
}
