//! External address books: books of a connected account sync both ways with Homy.

use crate::common;
use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{Path, State},
    http::{HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{any, get, post},
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as B64URL},
};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

async fn serve(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{addr}")
}

/// Bea, in her own household on the same server, with an app password: her CardDAV plays the
/// account's server. Returns her token, the secret and her Family book.
async fn remote_household(app: &Router) -> (String, String, String) {
    let r = register(app, "bea@example.com", None).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let bea = r.json["token"].as_str().unwrap().to_string();
    let p = send(
        app,
        "POST",
        "/api/contacts/app-passwords",
        Some(&bea),
        Some(json!({"name": "Homy of the Kellers"})),
    )
    .await;
    assert_eq!(p.status, 201, "{:?}", p.json);
    let secret = p.json["secret"].as_str().unwrap().to_string();
    let books = send(app, "GET", "/api/contact-books", Some(&bea), None).await;
    let family = books
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["is_default"] == true)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    (bea, secret, family)
}

/// Names of a book's contacts, sorted.
async fn names(app: &Router, token: &str, book: &str) -> Vec<String> {
    let r = send(
        app,
        "GET",
        &format!("/api/contacts?address_book_id={book}"),
        Some(token),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let mut n: Vec<String> = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect();
    n.sort();
    n
}

async fn contact_id(app: &Router, token: &str, book: &str, name: &str) -> String {
    let r = send(
        app,
        "GET",
        &format!("/api/contacts?address_book_id={book}"),
        Some(token),
        None,
    )
    .await;
    r.json
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == name)
        .unwrap_or_else(|| panic!("{name} not in {:?}", r.json))["id"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn add_contact(app: &Router, token: &str, book: &str, name: &str) -> String {
    let r = send(
        app,
        "POST",
        "/api/contacts",
        Some(token),
        Some(json!({"name": name, "address_book_id": book})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["id"].as_str().unwrap().to_string()
}

async fn rename(app: &Router, token: &str, id: &str, name: &str) {
    let r = send(
        app,
        "PATCH",
        &format!("/api/contacts/{id}"),
        Some(token),
        Some(json!({"name": name})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

async fn check(app: &Router, token: &str, connection: &str) {
    let r = send(
        app,
        "POST",
        &format!("/api/connections/{connection}/check"),
        Some(token),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

// ---------------------------------------------------------------- CardDAV

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn carddav_address_books_sync_both_ways(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let base = serve(app.clone()).await;
    let t = owner(&app).await;
    let (bea, secret, bea_book) = remote_household(&app).await;
    add_contact(&app, &bea, &bea_book, "Ana Keller").await;

    let connect = |password: &str| {
        json!({"provider": "other", "account": "bea@example.com", "password": password,
               "services": ["contacts"], "servers": {"carddav": format!("{base}/dav/")}})
    };
    let r = send(
        &app,
        "POST",
        "/api/connections",
        Some(&t),
        Some(connect("nope")),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    assert!(
        r.json["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("refused"),
        "{:?}",
        r.json
    );
    let r = send(
        &app,
        "POST",
        "/api/connections",
        Some(&t),
        Some(connect(&secret)),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["services"], json!(["contacts"]));
    let conn = r.json["id"].as_str().unwrap().to_string();

    // Bea's books, none added yet.
    let r = send(
        &app,
        "GET",
        &format!("/api/connections/{conn}/address-books"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let remote = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["remote_id"].as_str().unwrap().contains(&bea_book))
        .unwrap_or_else(|| panic!("{:?}", r.json))
        .clone();
    assert_eq!(remote["writable"], true);
    assert_eq!(remote["address_book_id"], Value::Null);

    let add = json!({"remote_id": remote["remote_id"], "name": "Bea's contacts"});
    let r = send(
        &app,
        "POST",
        &format!("/api/connections/{conn}/address-books"),
        Some(&t),
        Some(add.clone()),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["source"], "carddav");
    assert_eq!(r.json["name"], "Bea's contacts");
    assert_eq!(r.json["read_only"], false);
    assert_eq!(r.json["sync_error"], Value::Null, "{:?}", r.json);
    let book = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        &format!("/api/connections/{conn}/address-books"),
        Some(&t),
        Some(add),
    )
    .await;
    assert_eq!(r.status, 409, "added once");
    assert_eq!(names(&app, &t, &book).await, ["Ana Keller"]);

    // Changes in Homy reach Bea's book.
    let ana = contact_id(&app, &t, &book, "Ana Keller").await;
    rename(&app, &t, &ana, "Ana Muster").await;
    add_contact(&app, &t, &book, "Luc").await;
    check(&app, &t, &conn).await;
    assert_eq!(names(&app, &bea, &bea_book).await, ["Ana Muster", "Luc"]);
    // Nothing is sent twice.
    check(&app, &t, &conn).await;
    assert_eq!(names(&app, &bea, &bea_book).await, ["Ana Muster", "Luc"]);

    // Changes on Bea's side reach Homy.
    let luc_there = contact_id(&app, &bea, &bea_book, "Luc").await;
    rename(&app, &bea, &luc_there, "Luc Blanc").await;
    let ana_there = contact_id(&app, &bea, &bea_book, "Ana Muster").await;
    let r = send(
        &app,
        "DELETE",
        &format!("/api/contacts/{ana_there}"),
        Some(&bea),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    check(&app, &t, &conn).await;
    assert_eq!(names(&app, &t, &book).await, ["Luc Blanc"]);

    // Both changed: the account wins.
    let luc = contact_id(&app, &t, &book, "Luc Blanc").await;
    rename(&app, &t, &luc, "Luc in Homy").await;
    rename(&app, &bea, &luc_there, "Luc on the server").await;
    check(&app, &t, &conn).await;
    assert_eq!(names(&app, &t, &book).await, ["Luc on the server"]);
    assert_eq!(names(&app, &bea, &bea_book).await, ["Luc on the server"]);

    // A deletion in Homy goes there too.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/contacts/{luc}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    check(&app, &t, &conn).await;
    assert!(names(&app, &bea, &bea_book).await.is_empty());

    // Another member sees neither the account's books nor this one (in the owner's space).
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let r = register(&app, "cleo@example.com", inv.json["code"].as_str()).await;
    let cleo = r.json["token"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "GET",
        &format!("/api/connections/{conn}/address-books"),
        Some(&cleo),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    let books = send(&app, "GET", "/api/contact-books", Some(&cleo), None).await;
    assert!(
        books
            .json
            .as_array()
            .unwrap()
            .iter()
            .all(|b| b["id"] != book.as_str()),
        "{:?}",
        books.json
    );

    // On its own, the book syncs as a job: once when it is due, and not while syncs are off.
    use homy_core::contacts::remote::queue_due;
    let later = async || {
        sqlx::query("DELETE FROM jobs")
            .execute(&state.db)
            .await
            .unwrap();
        sqlx::query("UPDATE address_books SET synced_at = now() - interval '1 hour' WHERE account_id IS NOT NULL")
            .execute(&state.db)
            .await
            .unwrap();
    };
    later().await;
    assert_eq!(queue_due(&state.db).await.unwrap(), 1);
    assert_eq!(queue_due(&state.db).await.unwrap(), 0);
    let uri = "/api/activity/jobs?list=waiting";
    let r = send(&app, "GET", uri, Some(&t), None).await;
    assert_eq!(r.json[0]["kind"], "contacts.sync");
    assert_eq!(r.json[0]["label"], "Bea's contacts");
    let r = send(&app, "GET", uri, Some(&cleo), None).await;
    assert_eq!(r.json[0]["private"], true, "{:?}", r.json);
    add_contact(&app, &bea, &bea_book, "Mia").await;
    drain(&state, 5).await;
    assert_eq!(names(&app, &t, &book).await, ["Mia"]);
    later().await;
    let off = Some(json!({"enabled": false}));
    let r = send(
        &app,
        "PUT",
        "/api/activity/groups/contacts_sync",
        Some(&t),
        off,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(queue_due(&state.db).await.unwrap(), 0);

    // Turning contacts off removes the book from Homy, and nothing from Bea's.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/connections/{conn}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);
    let books = send(&app, "GET", "/api/contact-books", Some(&t), None).await;
    assert!(
        books
            .json
            .as_array()
            .unwrap()
            .iter()
            .all(|b| b["id"] != book.as_str()),
        "{:?}",
        books.json
    );
    assert_eq!(names(&app, &bea, &bea_book).await, ["Mia"]);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn read_only_books_and_the_contacts_app(db: PgPool) {
    let (app, _) = test_app_with_state(db.clone(), &[("HOMY_ALLOW_SIGNUP", "true")]);
    let base = serve(app.clone()).await;
    let t = owner(&app).await;
    let (bea, secret, bea_book) = remote_household(&app).await;
    add_contact(&app, &bea, &bea_book, "Ana").await;
    let r = send(
        &app,
        "POST",
        "/api/connections",
        Some(&t),
        Some(
            json!({"provider": "other", "account": "bea@example.com", "password": secret,
                   "services": ["contacts"], "servers": {"carddav": format!("{base}/dav/")}}),
        ),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let conn = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "GET",
        &format!("/api/connections/{conn}/address-books"),
        Some(&t),
        None,
    )
    .await;
    let remote = r.json[0]["remote_id"].clone();
    let r = send(
        &app,
        "POST",
        &format!("/api/connections/{conn}/address-books"),
        Some(&t),
        Some(json!({"remote_id": remote, "space": "family"})),
    )
    .await;
    assert_eq!(r.status, 201, "the owner adds a Family book: {:?}", r.json);
    let book = r.json["id"].as_str().unwrap().to_string();
    // The account says it can't be written (as a server without write access would).
    sqlx::query("UPDATE address_books SET read_only = true WHERE id = $1::uuid")
        .bind(&book)
        .execute(&db)
        .await
        .unwrap();
    let r = send(
        &app,
        "POST",
        "/api/contacts",
        Some(&t),
        Some(json!({"name": "Not here", "address_book_id": book})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    // The account's changes still come in.
    add_contact(&app, &bea, &bea_book, "Bo").await;
    check(&app, &t, &conn).await;
    assert_eq!(names(&app, &t, &book).await, ["Ana", "Bo"]);

    // Contacts off for the household: the service and the books' list go away.
    let catalog = send(&app, "GET", "/api/apps/catalog", Some(&t), None).await;
    let enabled: Vec<&str> = catalog
        .json
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .filter(|a| *a != "contacts")
        .collect();
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&t),
        Some(json!({"enabled": enabled})),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    let r = send(
        &app,
        "GET",
        &format!("/api/connections/{conn}/address-books"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 404, "{:?}", r.json);
    let p = send(&app, "GET", "/api/connections/providers", Some(&t), None).await;
    let other = p
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "other")
        .unwrap();
    assert!(
        !other["services"]
            .as_array()
            .unwrap()
            .contains(&json!("contacts")),
        "{other:?}"
    );
}

// ---------------------------------------------------------------- Google over CardDAV

#[derive(Clone)]
struct Google {
    homy: String,
    basic: String,
    book: String,
}

fn id_token(email: &str) -> String {
    format!(
        "h.{}.s",
        B64URL.encode(json!({"email": email, "sub": "1"}).to_string())
    )
}

async fn google_token(body: String) -> Json<Value> {
    assert!(body.contains("client_secret=g-secret"), "{body}");
    Json(
        json!({"access_token": "g-tok", "refresh_token": "g-refresh", "expires_in": 3600,
                "id_token": id_token("ann@gmail.com")}),
    )
}

/// Google's CardDAV, played by Homy: requests are passed on with Bea's app password, and new
/// cards are POSTed to the book, as Google wants.
async fn google_dav(
    State(g): State<Google>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let bearer = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v == "Bearer g-tok");
    if !bearer {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let path = uri.path().to_string();
    if path == "/.well-known/carddav" {
        return (
            StatusCode::MOVED_PERMANENTLY,
            [("location", format!("/dav/addressbooks/{}/", g.book))],
        )
            .into_response();
    }
    let client = reqwest::Client::new();
    let (method, target, created) = if method == Method::POST {
        let name = format!("g-{}.vcf", uuid::Uuid::new_v4());
        (Method::PUT, format!("{path}{name}"), true)
    } else {
        // Google answers PUT only on cards that exist.
        if method == Method::PUT && headers.get("if-match").is_none() {
            return StatusCode::METHOD_NOT_ALLOWED.into_response();
        }
        (method, path.clone(), false)
    };
    let mut req = client
        .request(method, format!("{}{target}", g.homy))
        .header("authorization", &g.basic)
        .body(body.to_vec());
    for h in ["depth", "if-match", "if-none-match", "content-type"] {
        if let Some(v) = headers.get(h) {
            req = req.header(h, v.to_str().unwrap());
        }
    }
    if created {
        req = req.header("if-none-match", "*");
    }
    let resp = req.send().await.unwrap();
    let status = StatusCode::from_u16(resp.status().as_u16()).unwrap();
    let etag = resp
        .headers()
        .get("etag")
        .map(|v| v.to_str().unwrap().to_string());
    let text = resp.text().await.unwrap();
    let mut out = (status, text).into_response();
    if let Some(e) = etag {
        out.headers_mut().insert("etag", e.parse().unwrap());
    }
    if created {
        out.headers_mut()
            .insert("location", target.parse().unwrap());
    }
    out
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn google_contacts_sync_over_carddav(db: PgPool) {
    let (homy, _) = test_app_with_state(db.clone(), &[("HOMY_ALLOW_SIGNUP", "true")]);
    let homy_base = serve(homy.clone()).await;
    let (bea, secret, bea_book) = remote_household(&homy).await;
    add_contact(&homy, &bea, &bea_book, "Ana").await;
    let mock = Google {
        homy: homy_base,
        basic: format!("Basic {}", B64.encode(format!("bea@example.com:{secret}"))),
        book: bea_book.clone(),
    };
    let google = serve(
        Router::new()
            .route("/token", post(google_token))
            .route("/.well-known/carddav", any(google_dav))
            .route("/dav/{*rest}", any(google_dav))
            .with_state(mock),
    )
    .await;
    let (app, _) = test_app_with_state(
        db,
        &[
            ("HOMY_ALLOW_SIGNUP", "true"),
            ("HOMY_GOOGLE_CLIENT_ID", "g-client"),
            ("HOMY_GOOGLE_CLIENT_SECRET", "g-secret"),
            ("HOMY_GOOGLE_AUTH_URL", &format!("{google}/auth")),
            ("HOMY_GOOGLE_TOKEN_URL", &format!("{google}/token")),
            (
                "HOMY_GOOGLE_CARDDAV_URL",
                &format!("{google}/.well-known/carddav"),
            ),
        ],
    );
    let t = owner(&app).await;

    let r = send(
        &app,
        "POST",
        "/api/connections/oauth/google",
        Some(&t),
        Some(json!({"services": ["contacts"], "return_to": "https://homy.example.org/settings"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let url = reqwest::Url::parse(r.json["url"].as_str().unwrap()).unwrap();
    let q: HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert!(q["scope"].contains("auth/carddav"), "{}", q["scope"]);
    assert!(!q["scope"].contains("mail.google.com"), "{}", q["scope"]);
    let (status, _, _) = send_raw(
        &app,
        axum::http::Request::builder()
            .uri(format!(
                "/api/connections/oauth/callback?state={}&code=good",
                q["state"]
            ))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, 303);
    let list = send(&app, "GET", "/api/connections", Some(&t), None).await;
    let c = &list.json[0];
    assert_eq!(c["services"], json!(["contacts"]), "{c:?}");
    let conn = c["id"].as_str().unwrap().to_string();

    let r = send(
        &app,
        "GET",
        &format!("/api/connections/{conn}/address-books"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json.as_array().unwrap().len(), 1, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        &format!("/api/connections/{conn}/address-books"),
        Some(&t),
        Some(json!({"remote_id": r.json[0]["remote_id"]})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["source"], "google");
    let book = r.json["id"].as_str().unwrap().to_string();
    assert_eq!(names(&app, &t, &book).await, ["Ana"]);

    // A new contact is POSTed; an edit is a PUT over its ETag.
    let id = add_contact(&app, &t, &book, "Luc").await;
    check(&app, &t, &conn).await;
    assert_eq!(names(&homy, &bea, &bea_book).await, ["Ana", "Luc"]);
    rename(&app, &t, &id, "Luc Blanc").await;
    check(&app, &t, &conn).await;
    assert_eq!(names(&homy, &bea, &bea_book).await, ["Ana", "Luc Blanc"]);
    assert_eq!(names(&app, &t, &book).await, ["Ana", "Luc Blanc"]);
}

// ---------------------------------------------------------------- Microsoft Graph

#[derive(Clone, Default)]
struct Graph {
    contacts: Arc<Mutex<Vec<Value>>>,
}

fn graph_ok(h: &HeaderMap) -> bool {
    h.get("authorization")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v == "Bearer ms-tok")
}

async fn ms_token(body: String) -> Json<Value> {
    assert!(body.contains("client_secret=m-secret"), "{body}");
    Json(
        json!({"access_token": "ms-tok", "refresh_token": "ms-refresh", "expires_in": 3600,
                "id_token": id_token("ann@outlook.com")}),
    )
}

async fn graph_list(State(g): State<Graph>, h: HeaderMap) -> Response {
    if !graph_ok(&h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    Json(json!({"value": *g.contacts.lock().unwrap()})).into_response()
}

async fn graph_create(State(g): State<Graph>, h: HeaderMap, Json(mut c): Json<Value>) -> Response {
    if !graph_ok(&h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let mut all = g.contacts.lock().unwrap();
    c["id"] = json!(format!("c{}", all.len() + 1));
    c["changeKey"] = json!("k1");
    all.push(c.clone());
    (StatusCode::CREATED, Json(c)).into_response()
}

async fn graph_contact(
    State(g): State<Graph>,
    method: Method,
    h: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    if !graph_ok(&h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let mut all = g.contacts.lock().unwrap();
    let Some(pos) = all.iter().position(|c| c["id"] == id.as_str()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if method == Method::DELETE {
        all.remove(pos);
        return StatusCode::NO_CONTENT.into_response();
    }
    let patch: Value = serde_json::from_slice(&body).unwrap();
    let c = &mut all[pos];
    for (k, v) in patch.as_object().unwrap() {
        c[k] = v.clone();
    }
    let n: u32 = c["changeKey"].as_str().unwrap()[1..].parse().unwrap();
    c["changeKey"] = json!(format!("k{}", n + 1));
    Json(c.clone()).into_response()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn microsoft_contacts_map_graph_contacts(db: PgPool) {
    let mock = Graph::default();
    mock.contacts.lock().unwrap().push(json!({
        "id": "c0", "changeKey": "k1", "displayName": "Ana Keller", "givenName": "Ana",
        "surname": "Keller", "companyName": "Migros",
        "emailAddresses": [{"address": "ana@example.com", "name": "Ana"}],
        "mobilePhone": "+41 79 123 45 67", "businessPhones": [], "homePhones": [],
        "homeAddress": {"city": "Zürich"}, "birthday": "1990-05-04T00:00:00Z"
    }));
    let ms = serve(
        Router::new()
            .route("/token", post(ms_token))
            .route(
                "/graph/me/contactFolders",
                get(|| async { Json(json!({"value": []})) }),
            )
            .route("/graph/me/contacts", get(graph_list).post(graph_create))
            .route(
                "/graph/me/contacts/{id}",
                axum::routing::patch(graph_contact).delete(graph_contact),
            )
            .with_state(mock.clone()),
    )
    .await;
    let (app, _) = test_app_with_state(
        db,
        &[
            ("HOMY_MICROSOFT_CLIENT_ID", "m-client"),
            ("HOMY_MICROSOFT_CLIENT_SECRET", "m-secret"),
            ("HOMY_MICROSOFT_AUTH_URL", &format!("{ms}/auth")),
            ("HOMY_MICROSOFT_TOKEN_URL", &format!("{ms}/token")),
            ("HOMY_MICROSOFT_GRAPH_URL", &format!("{ms}/graph")),
        ],
    );
    let t = owner(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/connections/oauth/microsoft",
        Some(&t),
        Some(json!({"services": ["contacts"], "return_to": "https://homy.example.org/settings"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let url = reqwest::Url::parse(r.json["url"].as_str().unwrap()).unwrap();
    let q: HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert!(q["scope"].contains("Contacts.ReadWrite"), "{}", q["scope"]);
    let (status, _, _) = send_raw(
        &app,
        axum::http::Request::builder()
            .uri(format!(
                "/api/connections/oauth/callback?state={}&code=good",
                q["state"]
            ))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, 303);
    let list = send(&app, "GET", "/api/connections", Some(&t), None).await;
    let conn = list.json[0]["id"].as_str().unwrap().to_string();

    let r = send(
        &app,
        "GET",
        &format!("/api/connections/{conn}/address-books"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json[0]["remote_id"], "default");
    let r = send(
        &app,
        "POST",
        &format!("/api/connections/{conn}/address-books"),
        Some(&t),
        Some(json!({"remote_id": "default"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["source"], "microsoft");
    assert_eq!(r.json["sync_error"], Value::Null, "{:?}", r.json);
    let book = r.json["id"].as_str().unwrap().to_string();

    let id = contact_id(&app, &t, &book, "Ana Keller").await;
    let ana = send(&app, "GET", &format!("/api/contacts/{id}"), Some(&t), None).await;
    assert_eq!(ana.json["organization"], "Migros", "{:?}", ana.json);
    assert_eq!(ana.json["emails"][0]["value"], "ana@example.com");
    assert_eq!(ana.json["phones"][0]["value"], "+41 79 123 45 67");
    assert_eq!(ana.json["addresses"][0]["locality"], "Zürich");
    assert_eq!(ana.json["birthday"], "1990-05-04");

    // A phone added in Homy reaches Microsoft; a new contact is created there.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/contacts/{id}"),
        Some(&t),
        Some(
            json!({"phones": [{"label": "mobile", "value": "+41 79 123 45 67"},
                                {"label": "work", "value": "+41 44 000 00 00"}]}),
        ),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    add_contact(&app, &t, &book, "Luc").await;
    check(&app, &t, &conn).await;
    {
        let all = mock.contacts.lock().unwrap();
        let ana = all.iter().find(|c| c["id"] == "c0").unwrap();
        assert_eq!(ana["businessPhones"], json!(["+41 44 000 00 00"]), "{ana}");
        assert_eq!(ana["companyName"], "Migros");
        assert!(all.iter().any(|c| c["displayName"] == "Luc"), "{all:?}");
    }

    // Deleted at Microsoft: gone from Homy.
    mock.contacts.lock().unwrap().retain(|c| c["id"] != "c0");
    check(&app, &t, &conn).await;
    assert_eq!(names(&app, &t, &book).await, ["Luc"]);
}
