use crate::common;
use common::*;
use serde_json::json;
use sqlx::PgPool;

fn token(r: &TestResponse) -> String {
    r.json["token"].as_str().unwrap().to_string()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_first_user_administers_the_installation(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let admin = owner(&app).await;
    let sam = token(&register(&app, "sam@example.com", None).await);

    let r = send(&app, "GET", "/api/me", Some(&admin), None).await;
    assert_eq!(r.json["is_admin"], true);
    let r = send(&app, "GET", "/api/me", Some(&sam), None).await;
    assert_eq!(r.json["is_admin"], false);

    // Non-admins get 403 everywhere in the admin area.
    for (m, uri) in [
        ("GET", "/api/instance/settings"),
        ("GET", "/api/instance/households"),
        ("GET", "/api/instance/users"),
    ] {
        assert_eq!(
            send(&app, m, uri, Some(&sam), None).await.status,
            403,
            "{uri}"
        );
    }

    // Households and users, with sizes and counts only.
    let r = send(&app, "GET", "/api/instance/households", Some(&admin), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let list = r.json.as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["owner_email"], "owner@example.com");
    assert_eq!(list[0]["members"], 1);
    assert_eq!(list[0]["storage_bytes"], 0);
    let r = send(&app, "GET", "/api/instance/users", Some(&admin), None).await;
    let users = r.json.as_array().unwrap();
    assert_eq!(users.len(), 2);
    assert_eq!(users[1]["households"], 1);
    let sam_id = users[1]["id"].as_str().unwrap().to_string();
    let admin_id = users[0]["id"].as_str().unwrap().to_string();

    // The last admin stays; a second admin can be added and removed.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/instance/users/{admin_id}"),
        Some(&admin),
        Some(json!({"is_admin": false})),
    )
    .await;
    assert_eq!(r.status, 400);
    let r = send(
        &app,
        "PATCH",
        &format!("/api/instance/users/{sam_id}"),
        Some(&admin),
        Some(json!({"is_admin": true})),
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["is_admin"], true);
    assert_eq!(
        send(&app, "GET", "/api/instance/users", Some(&sam), None)
            .await
            .status,
        200
    );
    let r = send(
        &app,
        "PATCH",
        &format!("/api/instance/users/{admin_id}"),
        Some(&sam),
        Some(json!({"is_admin": false})),
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(
        send(&app, "GET", "/api/instance/users", Some(&admin), None)
            .await
            .status,
        403
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn signup_and_household_creation_follow_the_settings(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let r = send(&app, "GET", "/api/health", None, None).await;
    assert_eq!(r.json["first_run"], true);
    let admin = owner(&app).await;
    let r = send(&app, "GET", "/api/health", None, None).await;
    assert_eq!(r.json["signup"], "open");
    assert_eq!(r.json["first_run"], false);

    let r = send(
        &app,
        "PATCH",
        "/api/instance/settings",
        Some(&admin),
        Some(json!({"signup": "invite_only", "household_creation": "admins"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(
        r.json,
        json!({
            "signup": "invite_only", "household_creation": "admins",
            "external_storage": "owners", "storage_private_networks": true,
            "log_retention_days": 30, "log_max_mb": 1024,
            "log_detail_until": null, "log_detail_household": null
        })
    );
    let r = send(&app, "GET", "/api/health", None, None).await;
    assert_eq!(r.json["signup"], "invite_only");

    // Signing up needs a code now.
    let r = register(&app, "sam@example.com", None).await;
    assert_eq!(r.status, 403);
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&admin),
        Some(json!({"role": "member"})),
    )
    .await;
    let r = register(&app, "sam@example.com", inv.json["code"].as_str()).await;
    assert_eq!(r.status, 201);
    let sam = token(&r);

    // Only admins create households.
    let r = send(&app, "GET", "/api/me", Some(&sam), None).await;
    assert_eq!(r.json["can_create_households"], false);
    let r = send(
        &app,
        "POST",
        "/api/households",
        Some(&sam),
        Some(json!({"name": "Flat"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "POST",
        "/api/households",
        Some(&admin),
        Some(json!({"name": "Chalet"})),
    )
    .await;
    assert_eq!(r.status, 201);
    let chalet = r.json["id"].as_str().unwrap().to_string();

    // The admin deletes a household.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/instance/households/{chalet}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let r = send(&app, "GET", "/api/instance/households", Some(&admin), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn listed_emails_become_admins(db: PgPool) {
    let (app, _) = test_app_with_state(
        db,
        &[
            ("HOMY_ALLOW_SIGNUP", "true"),
            ("HOMY_ADMIN_EMAILS", "Ops@Example.com, x@y.z"),
        ],
    );
    owner(&app).await;
    let r = register(&app, "ops@example.com", None).await;
    let ops = token(&r);
    let r = send(&app, "GET", "/api/me", Some(&ops), None).await;
    assert_eq!(r.json["is_admin"], true);
    let r = register(&app, "sam@example.com", None).await;
    let r = send(&app, "GET", "/api/me", Some(&token(&r)), None).await;
    assert_eq!(r.json["is_admin"], false);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn signing_out_works_without_a_household(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    owner(&app).await;
    let sam = token(&register(&app, "sam@example.com", None).await);
    let r = send(
        &app,
        "DELETE",
        "/api/households/current",
        Some(&sam),
        Some(json!({"name": "Test home"})),
    )
    .await;
    assert_eq!(r.status, 204);
    let r = send(&app, "POST", "/api/auth/logout", Some(&sam), None).await;
    assert_eq!(r.status, 204);
    assert_eq!(
        send(&app, "GET", "/api/me", Some(&sam), None).await.status,
        401
    );
}
