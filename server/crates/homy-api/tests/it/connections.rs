//! Connected accounts: one sign-in per account, feeding mail and calendars.

use crate::common;
use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64URL};
use common::{fake_imap::*, *};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};

async fn serve(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{addr}")
}

async fn member(app: &Router, owner: &str, email: &str, body: Value) -> String {
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(owner),
        Some(body),
    )
    .await;
    assert_eq!(inv.status, 201, "{:?}", inv.json);
    let r = register(app, email, inv.json["code"].as_str()).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["token"].as_str().unwrap().to_string()
}

/// Bea, in her own household on the same server, with an app password: her CalDAV plays the
/// remote calendar server.
async fn remote_calendar(app: &Router) -> String {
    let r = register(app, "bea@example.com", None).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let bea = r.json["token"].as_str().unwrap().to_string();
    let p = send(
        app,
        "POST",
        "/api/calendar/app-passwords",
        Some(&bea),
        Some(json!({"name": "Homy of the Kellers"})),
    )
    .await;
    p.json["secret"].as_str().unwrap().to_string()
}

fn ids(v: &Value, key: &str) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x[key].as_str().unwrap_or_default().to_string())
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn password_accounts_test_each_service_and_belong_to_their_member(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let base = serve(app.clone()).await;
    let t = owner(&app).await;
    let secret = remote_calendar(&app).await;
    let imap = FakeImap::start("bea@example.com", &secret).await;

    let offered = send(&app, "GET", "/api/connections/providers", Some(&t), None).await;
    assert_eq!(offered.status, 200, "{:?}", offered.json);
    let names = ids(&offered.json, "id");
    assert!(names.contains(&"icloud".to_string()) && names.contains(&"other".to_string()));
    assert!(
        !names.contains(&"google".to_string()),
        "no client: {names:?}"
    );
    let icloud = offered
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "icloud")
        .unwrap();
    assert_eq!(icloud["servers"]["imap"]["host"], "imap.mail.me.com");
    assert_eq!(icloud["auth"], "app_password");

    let body = |password: &str| {
        json!({
            "provider": "other", "account": "bea@example.com", "password": password,
            "services": ["mail", "calendar"], "mail_agent_access": "read",
            "servers": {"imap": {"host": "127.0.0.1", "port": imap.port, "tls": false},
                        "caldav": format!("{base}/dav/")},
            "mail": {"monitors": [{"kind": "bills"}]},
        })
    };
    // Each service is tested before anything is saved.
    let r = send(
        &app,
        "POST",
        "/api/connections",
        Some(&t),
        Some(body("nope")),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    let r = send(&app, "GET", "/api/connections", Some(&t), None).await;
    assert_eq!(r.json, json!([]));

    let r = send(
        &app,
        "POST",
        "/api/connections",
        Some(&t),
        Some(body(&secret)),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let id = r.json["id"].as_str().unwrap().to_string();
    assert_eq!(r.json["services"], json!(["mail", "calendar"]));
    assert_eq!(r.json["mail_agent_access"], "read");
    assert_eq!(r.json["status"], "ok");
    let mailbox = r.json["mailbox_id"].as_str().unwrap().to_string();
    let account = r.json["calendar_account_id"].as_str().unwrap().to_string();

    let m = send(&app, "GET", "/api/mailboxes", Some(&t), None).await;
    assert_eq!(m.json["mailboxes"][0]["id"], mailbox.as_str());
    assert_eq!(m.json["mailboxes"][0]["connection_id"], id.as_str());
    assert_eq!(m.json["mailboxes"][0]["monitors"][0]["kind"], "bills");
    let a = send(&app, "GET", "/api/calendar/accounts", Some(&t), None).await;
    assert_eq!(a.json[0]["id"], account.as_str());
    let remote = send(
        &app,
        "GET",
        &format!("/api/calendar/accounts/{account}/calendars"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(remote.status, 200, "{:?}", remote.json);
    assert!(!remote.json.as_array().unwrap().is_empty());

    // The account is its member's: anyone else gets 404, a guest can't connect.
    let ana = member(&app, &t, "ana@example.com", json!({"role": "admin"})).await;
    for (method, body) in [
        ("GET", None),
        ("PATCH", Some(json!({"mail_agent_access": "send"}))),
        ("DELETE", None),
    ] {
        let r = send(
            &app,
            method,
            &format!("/api/connections/{id}"),
            Some(&ana),
            body,
        )
        .await;
        assert_eq!(r.status, 404, "{method}");
    }
    let r = send(&app, "GET", "/api/connections", Some(&ana), None).await;
    assert_eq!(r.json, json!([]));
    let guest = member(
        &app,
        &t,
        "nana@example.com",
        json!({"role": "member", "profile": "guest"}),
    )
    .await;
    let r = send(
        &app,
        "POST",
        "/api/connections",
        Some(&guest),
        Some(body(&secret)),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "GET",
        "/api/connections/providers",
        Some(&guest),
        None,
    )
    .await;
    assert_eq!(r.json, json!([]));

    // Turning calendar off removes the calendar account; turning it on tests it again.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/connections/{id}"),
        Some(&t),
        Some(json!({"services": ["mail"], "mail_agent_access": "draft"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["services"], json!(["mail"]));
    assert_eq!(r.json["mail_agent_access"], "draft");
    let a = send(&app, "GET", "/api/calendar/accounts", Some(&t), None).await;
    assert_eq!(a.json, json!([]));
    let r = send(
        &app,
        "PATCH",
        &format!("/api/connections/{id}"),
        Some(&t),
        Some(json!({"services": ["mail", "calendar"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["services"], json!(["mail", "calendar"]));
    // A wrong new password is refused and changes nothing.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/connections/{id}"),
        Some(&t),
        Some(json!({"password": "wrong"})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);

    // Turning mail off leaves the calendar; disconnecting removes everything.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/connections/{id}"),
        Some(&t),
        Some(json!({"services": ["calendar"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let m = send(&app, "GET", "/api/mailboxes", Some(&t), None).await;
    assert!(
        m.json["mailboxes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["id"] != mailbox.as_str()),
        "{:?}",
        m.json
    );
    let r = send(
        &app,
        "GET",
        &format!("/api/connections/{id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["services"], json!(["calendar"]));
    assert_eq!(r.json["mailbox_id"], Value::Null);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/connections/{id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let a = send(&app, "GET", "/api/calendar/accounts", Some(&t), None).await;
    assert_eq!(a.json, json!([]));
    let r = send(&app, "GET", "/api/connections", Some(&t), None).await;
    assert_eq!(r.json, json!([]));

    // Email has no way in of its own any more: an address is a connected account.
    let r = send(
        &app,
        "POST",
        "/api/mailboxes",
        Some(&t),
        Some(
            json!({"address": "bea@example.com", "host": "127.0.0.1", "port": imap.port,
                    "tls": false, "password": secret}),
        ),
    )
    .await;
    assert_eq!(r.status, 405, "{:?}", r.json);
    let r = send(&app, "GET", "/api/connections", Some(&t), None).await;
    assert_eq!(r.json, json!([]));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn admins_choose_providers_and_services(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let ana = member(&app, &t, "ana@example.com", json!({"role": "member"})).await;

    let r = send(
        &app,
        "PUT",
        "/api/instance/connections/icloud",
        Some(&ana),
        Some(json!({"enabled": false})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "PUT",
        "/api/instance/connections/icloud",
        Some(&t),
        Some(json!({"enabled": false})),
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);
    let offered = send(&app, "GET", "/api/connections/providers", Some(&ana), None).await;
    assert!(!ids(&offered.json, "id").contains(&"icloud".to_string()));
    let r = send(
        &app,
        "POST",
        "/api/connections",
        Some(&ana),
        Some(
            json!({"provider": "icloud", "account": "ana@icloud.com", "password": "x",
                    "services": ["mail"]}),
        ),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json);

    // Other servers for mail only.
    let r = send(
        &app,
        "PUT",
        "/api/instance/connections/other",
        Some(&t),
        Some(json!({"enabled": true, "services": ["mail"]})),
    )
    .await;
    assert_eq!(r.status, 204);
    let offered = send(&app, "GET", "/api/connections/providers", Some(&ana), None).await;
    let other = offered
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "other")
        .unwrap()
        .clone();
    assert_eq!(other["services"], json!(["mail"]));
    let r = send(
        &app,
        "POST",
        "/api/connections",
        Some(&ana),
        Some(
            json!({"provider": "other", "account": "ana", "password": "x",
                    "services": ["calendar"], "servers": {"caldav": "https://dav.example.org"}}),
        ),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json);

    // Google, once its client is set; the secret never comes back.
    let r = send(
        &app,
        "PUT",
        "/api/instance/connections/google/client",
        Some(&t),
        Some(json!({"client_id": "cid.apps.googleusercontent.com", "client_secret": "s3cret"})),
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);
    let s = send(&app, "GET", "/api/instance/connections", Some(&t), None).await;
    assert_eq!(s.status, 200);
    assert!(!s.json.to_string().contains("s3cret"));
    assert!(
        s.json["redirect_uri"]
            .as_str()
            .unwrap()
            .ends_with("/api/connections/oauth/callback")
    );
    let google = s.json["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "google")
        .unwrap();
    assert_eq!(
        google["client"]["client_id"],
        "cid.apps.googleusercontent.com"
    );
    let icloud = s.json["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "icloud")
        .unwrap();
    assert_eq!(icloud["enabled"], false);
    let r = send(&app, "GET", "/api/instance/connections", Some(&ana), None).await;
    assert_eq!(r.status, 403);
    let offered = send(&app, "GET", "/api/connections/providers", Some(&ana), None).await;
    assert!(ids(&offered.json, "id").contains(&"google".to_string()));
}

// ---------------------------------------------------------------- Google

#[derive(Clone, Default)]
struct Google {
    codes: Arc<Mutex<u32>>,
    refreshes: Arc<Mutex<u32>>,
}

fn id_token(email: &str) -> String {
    format!(
        "h.{}.s",
        B64URL.encode(json!({"email": email, "sub": "1"}).to_string())
    )
}

async fn google_token(State(g): State<Google>, body: String) -> axum::response::Response {
    assert!(body.contains("client_secret=g-secret"), "{body}");
    if body.contains("grant_type=authorization_code") {
        // The first sign-in's token is already expired: its next use refreshes it.
        let mut n = g.codes.lock().unwrap();
        *n += 1;
        let expires = if *n == 1 { 0 } else { 3600 };
        return Json(json!({"access_token": "tok-1", "refresh_token": "r-1",
                           "expires_in": expires, "id_token": id_token("ann@gmail.com")}))
        .into_response();
    }
    *g.refreshes.lock().unwrap() += 1;
    (
        StatusCode::BAD_REQUEST,
        Json(json!({"error": "invalid_grant"})),
    )
        .into_response()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn one_google_sign_in_gives_mail_and_calendar(db: PgPool) {
    let mock = Google::default();
    let google = serve(
        Router::new()
            .route("/token", post(google_token))
            .route(
                "/calendarList",
                get(|h: HeaderMap| async move {
                    let ok = h
                        .get("authorization")
                        .is_some_and(|v| v.to_str().unwrap_or("") == "Bearer tok-1");
                    if !ok {
                        return StatusCode::UNAUTHORIZED.into_response();
                    }
                    Json(json!({"items": [{"id": "family@group", "summary": "Family",
                                           "accessRole": "owner"}]}))
                    .into_response()
                }),
            )
            .with_state(mock.clone()),
    )
    .await;
    let imap = FakeImap::start("ann@gmail.com", "tok-1").await;
    let imap_addr = format!("127.0.0.1:{}", imap.port);
    let (app, state) = test_app_with_state(
        db,
        &[
            ("HOMY_GOOGLE_CLIENT_ID", "g-client"),
            ("HOMY_GOOGLE_CLIENT_SECRET", "g-secret"),
            ("HOMY_GOOGLE_AUTH_URL", &format!("{google}/auth")),
            ("HOMY_GOOGLE_TOKEN_URL", &format!("{google}/token")),
            (
                "HOMY_GOOGLE_CALENDAR_LIST_URL",
                &format!("{google}/calendarList"),
            ),
            ("HOMY_GOOGLE_IMAP", &imap_addr),
        ],
    );
    let t = owner(&app).await;
    let return_to = "https://homy.example.org/settings/connections";

    let start = |services: Value| {
        json!({"services": services, "mail_agent_access": "draft", "return_to": return_to,
               "mail": {"monitors": [{"kind": "bills"}]}})
    };
    let r = send(
        &app,
        "POST",
        "/api/connections/oauth/google",
        Some(&t),
        Some(start(json!(["calendar", "mail"]))),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let url = reqwest::Url::parse(r.json["url"].as_str().unwrap()).unwrap();
    let q: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert!(url.as_str().starts_with(&format!("{google}/auth?")));
    assert!(
        q["scope"].contains("https://mail.google.com/"),
        "{}",
        q["scope"]
    );
    assert!(q["scope"].contains("auth/calendar"), "{}", q["scope"]);
    assert_eq!(q["include_granted_scopes"], "true");
    assert!(q["redirect_uri"].ends_with("/api/connections/oauth/callback"));
    let state_param = q["state"].clone();

    let callback = |state: &str| {
        axum::http::Request::builder()
            .uri(format!(
                "/api/connections/oauth/callback?state={state}&code=good-code"
            ))
            .body(Body::empty())
            .unwrap()
    };
    let (status, _, _) = send_raw(&app, callback(&state_param)).await;
    assert_eq!(status, 303);
    // A state works once.
    let (status, _, _) = send_raw(&app, callback(&state_param)).await;
    assert_eq!(status, 400);

    let list = send(&app, "GET", "/api/connections", Some(&t), None).await;
    assert_eq!(list.json.as_array().unwrap().len(), 1, "{:?}", list.json);
    let c = &list.json[0];
    assert_eq!(c["provider"], "google");
    assert_eq!(c["account"], "ann@gmail.com");
    assert_eq!(c["services"], json!(["mail", "calendar"]));
    assert_eq!(c["mail_agent_access"], "draft");
    assert_eq!(c["status"], "ok");
    let id = c["id"].as_str().unwrap().to_string();
    let account = c["calendar_account_id"].as_str().unwrap().to_string();
    let m = send(&app, "GET", "/api/mailboxes", Some(&t), None).await;
    assert_eq!(m.json["mailboxes"][0]["provider"], "google");
    assert_eq!(m.json["mailboxes"][0]["address"], "ann@gmail.com");

    // The token expired and the refresh is refused: the account asks to sign in again.
    let r = send(
        &app,
        "GET",
        &format!("/api/calendar/accounts/{account}/calendars"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    assert_eq!(*mock.refreshes.lock().unwrap(), 1);
    let r = send(
        &app,
        "GET",
        &format!("/api/connections/{id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["status"], "reauth");

    // Signing in again for mail renews the same connection and keeps its calendar.
    let r = send(
        &app,
        "POST",
        "/api/connections/oauth/google",
        Some(&t),
        Some(json!({"services": ["mail"], "connection_id": id, "return_to": return_to})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let url = reqwest::Url::parse(r.json["url"].as_str().unwrap()).unwrap();
    let q: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert!(q["scope"].contains("auth/calendar"), "asks for what it has");
    let (status, _, _) = send_raw(&app, callback(&q["state"])).await;
    assert_eq!(status, 303);
    let list = send(&app, "GET", "/api/connections", Some(&t), None).await;
    assert_eq!(list.json.as_array().unwrap().len(), 1);
    assert_eq!(list.json[0]["status"], "ok", "{:?}", list.json);
    assert_eq!(list.json[0]["services"], json!(["mail", "calendar"]));
    assert_eq!(list.json[0]["calendar_account_id"], account.as_str());
    // The mail check logs in with the new sign-in's token.
    imap.deliver(
        mail("<b1@x>", "factures@assura.ch", "Facture", Some("bill.pdf")),
        chrono::Utc::now().date_naive(),
    );
    drain(&state, 20).await;
    let r = send(&app, "GET", "/api/mailboxes", Some(&t), None).await;
    assert_eq!(
        r.json["mailboxes"][0]["last_error"],
        Value::Null,
        "{:?}",
        r.json
    );

    let picked = send(
        &app,
        "GET",
        &format!(
            "/api/mailboxes/{}/messages",
            r.json["mailboxes"][0]["id"].as_str().unwrap()
        ),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(picked.json[0]["status"], "handled", "{:?}", picked.json);
    let r = send(
        &app,
        "GET",
        &format!("/api/calendar/accounts/{account}/calendars"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json[0]["name"], "Family", "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn older_addresses_and_calendar_accounts_become_connections(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let (user, household): (uuid::Uuid, uuid::Uuid) =
        sqlx::query_as("SELECT user_id, household_id FROM household_members LIMIT 1")
            .fetch_one(&db)
            .await
            .unwrap();
    let key = state.storage.key();
    sqlx::query(
        "INSERT INTO mailboxes (id, household_id, user_id, provider, address, host, port, username,
             secret)
         VALUES ($1, $2, $3, 'google', 'ann@gmail.com', 'imap.gmail.com', 993, 'ann@gmail.com', $4),
                ($5, $2, $3, 'imap', 'ann@example.com', 'mail.example.com', 993, 'ann', $6)",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(household)
    .bind(user)
    .bind(key.seal(b"refresh-mail"))
    .bind(uuid::Uuid::now_v7())
    .bind(key.seal(b"pw"))
    .execute(&db)
    .await
    .unwrap();
    let creds = json!({"kind": "o_auth", "access_token": "a", "refresh_token": "refresh-cal",
                       "expires_at": 0});
    sqlx::query(
        "INSERT INTO calendar_accounts (id, household_id, user_id, provider, display, credentials)
         VALUES ($1, $2, $3, 'google', 'Ann@gmail.com', $4)",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(household)
    .bind(user)
    .bind(key.seal(creds.to_string().as_bytes()))
    .execute(&db)
    .await
    .unwrap();

    assert_eq!(homy_core::connections::adopt(&db, key).await.unwrap(), 3);
    assert_eq!(homy_core::connections::adopt(&db, key).await.unwrap(), 0);
    let list = send(&app, "GET", "/api/connections", Some(&t), None).await;
    let list = list.json.as_array().unwrap();
    assert_eq!(list.len(), 2, "{list:?}");
    let google = list.iter().find(|c| c["provider"] == "google").unwrap();
    assert_eq!(google["services"], json!(["mail", "calendar"]));
    assert!(google["mailbox_id"].is_string() && google["calendar_account_id"].is_string());
    let other = list.iter().find(|c| c["provider"] == "other").unwrap();
    assert_eq!(other["account"], "ann");
    assert_eq!(other["servers"]["imap"]["host"], "mail.example.com");
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM mailboxes WHERE secret IS NOT NULL OR connection_id IS NULL",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn proton_mail_goes_through_the_local_bridge(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let t = owner(&app).await;
    let imap = FakeImap::start("me@proton.me", "bridge-pass").await;

    let offered = send(&app, "GET", "/api/connections/providers", Some(&t), None).await;
    let proton = offered
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "proton")
        .expect("Proton Mail is offered")
        .clone();
    assert_eq!(proton["auth"], "app_password");
    assert_eq!(proton["services"], json!(["mail"]));
    assert_eq!(
        proton["servers"]["imap"],
        json!({"host": "127.0.0.1", "port": 1143, "tls": false})
    );
    assert_eq!(
        proton["servers"]["smtp"],
        json!({"host": "127.0.0.1", "port": 1025, "tls": false})
    );

    // Bridge on another port: the member changes it. A local host goes without TLS, or with
    // STARTTLS when the server offers it.
    let r = send(
        &app,
        "POST",
        "/api/connections",
        Some(&t),
        Some(json!({
            "provider": "proton", "account": "me@proton.me", "password": "bridge-pass",
            "services": ["mail"], "mail_agent_access": "read",
            "servers": {"imap": {"host": "127.0.0.1", "port": imap.port, "tls": false}},
            "mail": {"monitors": [{"kind": "bills"}]},
        })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["provider"], "proton");
    assert!(r.json["mailbox_id"].is_string());
}
