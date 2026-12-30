use crate::common;
use axum::{Router, body::Body, http::Request, routing::post};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Send with an `X-Household-Id` header.
pub(crate) async fn send_in(
    app: &Router,
    method: &str,
    uri: &str,
    token: &str,
    household: &str,
    body: Option<Value>,
) -> TestResponse {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("x-household-id", household);
    let req = match body {
        Some(b) => req
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&b).unwrap())),
        None => req.body(Body::empty()),
    }
    .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    TestResponse {
        status,
        json: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    }
}

async fn upload(app: &Router, token: &str, household: &str, name: &str, space: &str) -> String {
    let b = "homyboundary";
    let body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\n{space}\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
         Content-Type: text/plain\r\n\r\n{name} contents\r\n--{b}--\r\n"
    );
    let req = Request::post("/api/documents")
        .header("authorization", format!("Bearer {token}"))
        .header("x-household-id", household)
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    let json: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(status, 201, "{json:?}");
    json["id"].as_str().unwrap().to_string()
}

fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_string()
}

fn names(v: &Value) -> Vec<String> {
    let items = v.get("items").unwrap_or(v);
    let mut n: Vec<String> = items
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            d["title"]
                .as_str()
                .or(d["name"].as_str())
                .unwrap()
                .to_string()
        })
        .collect();
    n.sort();
    n
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn one_user_two_isolated_households(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let t = owner(&app).await;
    let first = send(&app, "GET", "/api/me", Some(&t), None).await;
    let home = first.json["current_household_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(first.json["can_create_households"], true);

    let r = send(
        &app,
        "POST",
        "/api/households",
        Some(&t),
        Some(json!({"name": "Chalet", "currency": "eur"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let chalet = id(&r.json);
    assert_eq!(r.json["currency"], "EUR");
    assert_eq!(r.json["role"], "owner");
    assert_eq!(r.json["apps_setup_done"], false);

    // A new household opens by default from now on.
    let r = send(&app, "GET", "/api/me", Some(&t), None).await;
    assert_eq!(r.json["current_household_id"], chalet.as_str());
    assert_eq!(r.json["households"].as_array().unwrap().len(), 2);

    // Documents stay in their household.
    upload(&app, &t, &home, "home.txt", "family").await;
    upload(&app, &t, &chalet, "chalet.txt", "family").await;
    let r = send_in(&app, "GET", "/api/documents", &t, &home, None).await;
    assert_eq!(names(&r.json), ["home"]);
    let r = send_in(&app, "GET", "/api/documents", &t, &chalet, None).await;
    assert_eq!(names(&r.json), ["chalet"]);

    // Apps are per household.
    let r = send_in(
        &app,
        "PUT",
        "/api/households/current/apps",
        &t,
        &chalet,
        Some(json!({"enabled": ["documents"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send_in(&app, "GET", "/api/shopping/lists", &t, &chalet, None).await;
    assert_eq!(r.status, 404);
    let r = send_in(&app, "GET", "/api/shopping/lists", &t, &home, None).await;
    assert_eq!(r.status, 200);

    // Switching back changes the default.
    let r = send(
        &app,
        "POST",
        &format!("/api/households/{home}/use"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let r = send(&app, "GET", "/api/me", Some(&t), None).await;
    assert_eq!(r.json["current_household_id"], home.as_str());

    // Someone else's household is not reachable.
    let other = register(&app, "other@example.com", None).await;
    let other_t = other.json["token"].as_str().unwrap();
    let r = send(
        &app,
        "POST",
        &format!("/api/households/{home}/use"),
        Some(other_t),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    let r = send_in(&app, "GET", "/api/documents", other_t, &home, None).await;
    assert_eq!(r.status, 403);

    // A name is required; an odd currency is refused.
    let r = send(
        &app,
        "POST",
        "/api/households",
        Some(&t),
        Some(json!({"name": " "})),
    )
    .await;
    assert_eq!(r.status, 400);
    let r = send(
        &app,
        "POST",
        "/api/households",
        Some(&t),
        Some(json!({"name": "X", "currency": "euro"})),
    )
    .await;
    assert_eq!(r.status, 400);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn join_with_a_code_and_api_tokens_stay_in_their_household(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let t = owner(&app).await;
    let home = send(&app, "GET", "/api/me", Some(&t), None).await.json["current_household_id"]
        .as_str()
        .unwrap()
        .to_string();
    let other = register(&app, "sam@example.com", None).await;
    let sam = other.json["token"].as_str().unwrap().to_string();
    let sams_home =
        send(&app, "GET", "/api/me", Some(&sam), None).await.json["current_household_id"]
            .as_str()
            .unwrap()
            .to_string();

    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let code = inv.json["code"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        "/api/invites/accept",
        Some(&sam),
        Some(json!({"code": code})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["id"], home.as_str());
    assert_eq!(r.json["role"], "member");

    // A second invite to the same household stays unused.
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let code2 = inv.json["code"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        "/api/invites/accept",
        Some(&sam),
        Some(json!({"code": code2})),
    )
    .await;
    assert_eq!(r.status, 409);
    let third = register(&app, "kim@example.com", Some(&code2)).await;
    assert_eq!(third.status, 201, "{:?}", third.json);

    // An API token works in its own household only.
    let r = send_in(
        &app,
        "POST",
        "/api/tokens",
        &sam,
        &sams_home,
        Some(json!({"name": "script"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let key = r.json["secret"].as_str().unwrap().to_string();
    let r = send(&app, "GET", "/api/documents", Some(&key), None).await;
    assert_eq!(r.status, 200);
    let r = send_in(&app, "GET", "/api/documents", &key, &sams_home, None).await;
    assert_eq!(r.status, 200);
    let r = send_in(&app, "GET", "/api/documents", &key, &home, None).await;
    assert_eq!(r.status, 403);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn leaving_keeps_private_items_for_the_owner_to_decide(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[("HOMY_ALLOW_SIGNUP", "true")]);
    let t = owner(&app).await;
    let home = send(&app, "GET", "/api/me", Some(&t), None).await.json["current_household_id"]
        .as_str()
        .unwrap()
        .to_string();
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "admin"})),
    )
    .await;
    let r = register(&app, "ada@example.com", inv.json["code"].as_str()).await;
    let ada = r.json["token"].as_str().unwrap().to_string();
    let ada_id = r.json["user"]["id"].as_str().unwrap().to_string();

    upload(&app, &ada, &home, "shared.txt", "family").await;
    upload(&app, &ada, &home, "diary.txt", "mine").await;
    let r = send(&app, "POST", "/api/events", Some(&ada), Some(json!({
        "title": "Therapy", "starts_at": "2026-12-28T09:00:00Z", "ends_at": "2026-12-28T10:00:00Z",
        "space": "mine"
    }))).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/tokens",
        Some(&ada),
        Some(json!({"name": "k"})),
    )
    .await;
    let key = r.json["secret"].as_str().unwrap().to_string();
    let blobs_before: i64 = sqlx::query_scalar("SELECT count(*) FROM files")
        .fetch_one(&db)
        .await
        .unwrap();

    // The last owner can't leave.
    let r = send(
        &app,
        "POST",
        "/api/households/current/leave",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 400);
    assert!(
        r.json["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("last owner"),
        "{:?}",
        r.json
    );

    let r = send(
        &app,
        "POST",
        "/api/households/current/leave",
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);

    // Family items stay; the private ones are kept out of sight until the owner decides.
    let r = send(&app, "GET", "/api/documents", Some(&t), None).await;
    assert_eq!(names(&r.json), ["shared"]);
    let r = send(
        &app,
        "GET",
        "/api/households/current/former-spaces",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let former = r.json.as_array().unwrap().clone();
    assert_eq!(former.len(), 1, "{former:?}");
    assert_eq!(former[0]["user_id"], json!(ada_id));
    assert_eq!(
        former[0]["items"], 3,
        "the diary, the event and her calendar"
    );
    let blobs_kept: i64 = sqlx::query_scalar("SELECT count(*) FROM files")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(blobs_kept, blobs_before);
    // Deleting them releases the diary's file.
    let space = former[0]["id"].as_str().unwrap();
    let path = format!("/api/households/current/former-spaces/{space}");
    let r = send(&app, "DELETE", &path, Some(&t), None).await;
    assert_eq!(r.status, 204, "{:?}", r.json);
    let r = send(
        &app,
        "GET",
        "/api/households/current/former-spaces",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json, json!([]));
    let blobs_after: i64 = sqlx::query_scalar("SELECT count(*) FROM files")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(blobs_after, blobs_before - 1);
    let r = send(&app, "GET", "/api/documents", Some(&key), None).await;
    assert_eq!(r.status, 401);

    // Ada is in no household now, and can still sign in, see herself and create one.
    let r = send(&app, "GET", "/api/me", Some(&ada), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert!(r.json["current_household_id"].is_null());
    assert!(r.json["role"].is_null());
    assert_eq!(r.json["households"], json!([]));
    let r = send(&app, "GET", "/api/documents", Some(&ada), None).await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "POST",
        "/api/households",
        Some(&ada),
        Some(json!({"name": "Flat"})),
    )
    .await;
    assert_eq!(r.status, 201);
    let _ = state;
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_owner_deletes_a_household_with_its_files(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[("HOMY_ALLOW_SIGNUP", "true")]);
    let t = owner(&app).await;
    let home = send(&app, "GET", "/api/me", Some(&t), None).await.json["current_household_id"]
        .as_str()
        .unwrap()
        .to_string();
    let chalet = id(&send(
        &app,
        "POST",
        "/api/households",
        Some(&t),
        Some(json!({"name": "Chalet"})),
    )
    .await
    .json);
    upload(&app, &t, &chalet, "lease.txt", "family").await;
    upload(&app, &t, &chalet, "keys.txt", "mine").await;
    upload(&app, &t, &home, "home.txt", "family").await;
    let r = send_in(
        &app,
        "POST",
        "/api/events",
        &t,
        &chalet,
        Some(json!({
            "title": "Ski", "starts_at": "2026-12-28T09:00:00Z", "ends_at": "2026-12-28T10:00:00Z"
        })),
    )
    .await;
    assert_eq!(r.status, 201);
    let key: String =
        sqlx::query_scalar("SELECT storage_key FROM files WHERE household_id = $1::uuid LIMIT 1")
            .bind(&chalet)
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(state.storage.server().get(&key).await.is_ok());

    // A member who isn't owner can't; the name must match.
    let inv = send_in(
        &app,
        "POST",
        "/api/households/current/invites",
        &t,
        &chalet,
        Some(json!({"role": "admin"})),
    )
    .await;
    let r = register(&app, "ada@example.com", inv.json["code"].as_str()).await;
    let ada = r.json["token"].as_str().unwrap().to_string();
    let r = send_in(
        &app,
        "DELETE",
        "/api/households/current",
        &ada,
        &chalet,
        Some(json!({"name": "Chalet"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send_in(
        &app,
        "DELETE",
        "/api/households/current",
        &t,
        &chalet,
        Some(json!({"name": "chalet!"})),
    )
    .await;
    assert_eq!(r.status, 400);

    let r = send_in(
        &app,
        "DELETE",
        "/api/households/current",
        &t,
        &chalet,
        Some(json!({"name": "Chalet"})),
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);

    let (files, events, members): (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM files WHERE household_id = $1::uuid),
                (SELECT count(*) FROM events WHERE household_id = $1::uuid),
                (SELECT count(*) FROM household_members WHERE household_id = $1::uuid)",
    )
    .bind(&chalet)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!((files, events, members), (0, 0, 0));
    assert!(state.storage.server().get(&key).await.is_err());

    // The other household is untouched and opens by default; Ada has none left.
    let r = send(&app, "GET", "/api/me", Some(&t), None).await;
    assert_eq!(r.json["current_household_id"], home.as_str());
    let r = send(&app, "GET", "/api/documents", Some(&t), None).await;
    assert_eq!(names(&r.json), ["home"]);
    let r = send(&app, "GET", "/api/me", Some(&ada), None).await;
    assert!(r.json["current_household_id"].is_null());
    // A stale household id answers 403, so the app can fall back.
    let r = send_in(&app, "GET", "/api/me", &t, &chalet, None).await;
    assert_eq!(r.status, 403);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn two_households_cannot_share_a_bot(db: PgPool) {
    async fn method(
        axum::extract::Path((_bot, _m)): axum::extract::Path<(String, String)>,
    ) -> axum::Json<Value> {
        axum::Json(json!({"ok": true, "result": {"id": 1, "is_bot": true, "username": "b"}}))
    }
    let fake = Router::new().route("/{bot}/{method}", post(method));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, fake).await.unwrap() });

    let (app, _) = test_app_with_state(
        db,
        &[("HOMY_TELEGRAM_API", &url), ("HOMY_ALLOW_SIGNUP", "true")],
    );
    let t = owner(&app).await;
    let other = register(&app, "sam@example.com", None).await;
    let sam = other.json["token"].as_str().unwrap().to_string();
    let token = "123456:ABCDEFGHIJKLMNOPQRSTUV";
    let r = send(
        &app,
        "PUT",
        "/api/channels/telegram",
        Some(&t),
        Some(json!({"token": token})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    // Saving it again in the same household is fine.
    let r = send(
        &app,
        "PUT",
        "/api/channels/telegram",
        Some(&t),
        Some(json!({"token": token})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(
        &app,
        "PUT",
        "/api/channels/telegram",
        Some(&sam),
        Some(json!({"token": token})),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json);
}
