use crate::common;
use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{Path, State},
    http::{HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{any, get, post},
};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};

const FROM: &str = "2026-12-01";
const TO: &str = "2027-02-28";

async fn serve(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{addr}")
}

/// Titles of the occurrences a member sees in `calendar` over the test window.
async fn titles(app: &Router, token: &str, calendar: &str) -> Vec<String> {
    let r = send(
        app,
        "GET",
        &format!("/api/events?from={FROM}&to={TO}&calendars={calendar}"),
        Some(token),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let mut t: Vec<String> = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["kind"] == "event")
        .map(|o| o["title"].as_str().unwrap().to_string())
        .collect();
    t.sort();
    t.dedup();
    t
}

fn vevent(uid: &str, summary: &str, start: &str, extra: &str) -> String {
    format!(
        "BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:{start}\r\nDURATION:PT1H\r\nSUMMARY:{summary}\r\n{extra}END:VEVENT\r\n"
    )
}

fn vcal(events: &str) -> String {
    format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\n{events}END:VCALENDAR\r\n")
}

/// Connect a CalDAV account the only way there is: a connected account with calendars. The
/// response is the connection; its `calendar_account_id` is the calendar account.
async fn connect_caldav(
    app: &Router,
    token: &str,
    url: &str,
    username: &str,
    password: &str,
) -> TestResponse {
    send(
        app,
        "POST",
        "/api/connections",
        Some(token),
        Some(json!({
            "provider": "other", "account": username, "password": password,
            "services": ["calendar"], "mail_agent_access": "none",
            "servers": {"caldav": url},
        })),
    )
    .await
}

async fn sync(app: &Router, token: &str, account: &str) {
    let r = send(
        app,
        "POST",
        &format!("/api/calendar/accounts/{account}/sync"),
        Some(token),
        None,
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);
}

// ---------------------------------------------------------------- ICS links

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn ics_links_are_read_only_calendars_that_follow_the_feed(db: PgPool) {
    let feed = Arc::new(Mutex::new(vcal(&format!(
        "{}{}",
        vevent("a", "School trip", "20261214T080000Z", ""),
        vevent(
            "b",
            "Holidays",
            "20261221T080000Z",
            "RRULE:FREQ=DAILY;COUNT=2\r\n"
        ),
    ))));
    let f = feed.clone();
    let base = serve(Router::new().route(
        "/school.ics",
        get(move || {
            let f = f.clone();
            async move {
                (
                    [("content-type", "text/calendar")],
                    f.lock().unwrap().clone(),
                )
            }
        }),
    ))
    .await;
    let app = test_app(db);
    let t = owner(&app).await;

    let r = send(
        &app,
        "POST",
        "/api/calendar/accounts/ics",
        Some(&t),
        Some(json!({"url": format!("{base}/nope.ics"), "name": "School"})),
    )
    .await;
    assert_eq!(r.status, 400, "a link that isn't a calendar is refused");

    let url = format!("{base}/school.ics");
    let r = send(
        &app,
        "POST",
        "/api/calendar/accounts/ics",
        Some(&t),
        Some(json!({"url": url, "name": "School", "space": "family", "color": "amber"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let cal = r.json["id"].as_str().unwrap().to_string();
    assert_eq!(r.json["source"], "ics");
    assert_eq!(r.json["read_only"], true);
    assert!(r.json["synced_at"].is_string());
    assert_eq!(titles(&app, &t, &cal).await, ["Holidays", "School trip"]);

    // Read-only, in the app and over CalDAV.
    let r = send(
        &app,
        "POST",
        "/api/events",
        Some(&t),
        Some(json!({"title": "Mine", "starts_at": "2026-12-15T10:00:00Z",
                    "ends_at": "2026-12-15T11:00:00Z", "calendar_id": cal})),
    )
    .await;
    assert_eq!(r.status, 400);

    // The feed changes: one event changed, one gone.
    *feed.lock().unwrap() = vcal(&vevent("a", "School trip (moved)", "20261215T080000Z", ""));
    let accounts = send(&app, "GET", "/api/calendar/accounts", Some(&t), None).await;
    let account = accounts.json[0]["id"].as_str().unwrap().to_string();
    assert_eq!(accounts.json[0]["provider"], "ics");
    sync(&app, &t, &account).await;
    assert_eq!(titles(&app, &t, &cal).await, ["School trip (moved)"]);

    // Disconnecting removes the calendar.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/calendar/accounts/{account}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let cals = send(&app, "GET", "/api/calendars", Some(&t), None).await;
    assert!(
        cals.json
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["id"] != cal.as_str())
    );
}

/// The external calendars synced last an hour ago.
async fn an_hour_later(db: &PgPool) {
    sqlx::query(
        "UPDATE calendars SET synced_at = now() - interval '1 hour' WHERE account_id IS NOT NULL",
    )
    .execute(db)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn scheduled_syncs_are_jobs(db: PgPool) {
    use homy_core::calendar::providers::queue_due;
    // `None`: the server is down.
    let feed = Arc::new(Mutex::new(Some(vcal(&vevent(
        "a",
        "Trip",
        "20261214T080000Z",
        "",
    )))));
    let f = feed.clone();
    let base = serve(Router::new().route(
        "/school.ics",
        get(move || {
            let f = f.clone();
            async move {
                match f.lock().unwrap().clone() {
                    Some(text) => ([("content-type", "text/calendar")], text).into_response(),
                    None => StatusCode::BAD_GATEWAY.into_response(),
                }
            }
        }),
    ))
    .await;
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/calendar/accounts/ics",
        Some(&t),
        Some(json!({"url": format!("{base}/school.ics"), "name": "School"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let cal = r.json["id"].as_str().unwrap().to_string();
    let get = async |uri: &str| send(&app, "GET", uri, Some(&t), None).await.json;
    let set = async |body: Value| {
        let uri = "/api/activity/groups/calendar_sync";
        let r = send(&app, "PUT", uri, Some(&t), Some(body)).await;
        assert_eq!(r.status, 200, "{:?}", r.json);
    };
    let group = async || {
        let all = get("/api/activity").await;
        let groups = all["groups"].as_array().unwrap().clone();
        groups
            .into_iter()
            .find(|g| g["id"] == "calendar_sync")
            .unwrap()
    };

    // Just synced: nothing is due. Later it is, once.
    assert_eq!(queue_due(&db).await.unwrap(), 0);
    an_hour_later(&db).await;
    assert_eq!(queue_due(&db).await.unwrap(), 1);
    assert_eq!(queue_due(&db).await.unwrap(), 0, "one waits already");
    let waiting = get("/api/activity/jobs?list=waiting").await;
    assert_eq!(waiting[0]["kind"], "calendar.sync");
    assert_eq!(waiting[0]["label"], "School");

    *feed.lock().unwrap() = Some(vcal(&vevent("a", "Trip (moved)", "20261215T080000Z", "")));
    assert_eq!(drain(&state, 5).await, 1);
    assert_eq!(titles(&app, &t, &cal).await, ["Trip (moved)"]);
    // Counted, and left out of the history.
    assert_eq!(group().await["done_today"], 1);
    assert_eq!(get("/api/activity/jobs?list=history").await, json!([]));

    // The server is down: the calendar says so, no job fails, and it waits for its next turn.
    *feed.lock().unwrap() = None;
    an_hour_later(&db).await;
    assert_eq!(queue_due(&db).await.unwrap(), 1);
    assert_eq!(drain(&state, 5).await, 1);
    assert_eq!(group().await["failed"], 0);
    let error: Option<String> =
        sqlx::query_scalar("SELECT sync_error FROM calendars WHERE account_id IS NOT NULL")
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(error.is_some());
    assert_eq!(queue_due(&db).await.unwrap(), 0);

    // Paused or off, nothing is queued; a member can still ask for a sync.
    *feed.lock().unwrap() = Some(vcal(&vevent("a", "Trip (last)", "20261215T080000Z", "")));
    an_hour_later(&db).await;
    set(json!({"paused": true})).await;
    assert_eq!(queue_due(&db).await.unwrap(), 0);
    set(json!({"paused": false, "enabled": false})).await;
    assert_eq!(queue_due(&db).await.unwrap(), 0);
    let accounts = get("/api/calendar/accounts").await;
    sync(&app, &t, accounts[0]["id"].as_str().unwrap()).await;
    assert_eq!(titles(&app, &t, &cal).await, ["Trip (last)"]);
    an_hour_later(&db).await;
    set(json!({"enabled": true})).await;
    assert_eq!(queue_due(&db).await.unwrap(), 1);

    // The app turned off: its calendars aren't synced.
    sqlx::query("DELETE FROM jobs").execute(&db).await.unwrap();
    sqlx::query("UPDATE households SET disabled_apps = '{calendar}'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(queue_due(&db).await.unwrap(), 0);
}

// ---------------------------------------------------------------- CalDAV

/// A second household on the same server, with an app password: the "remote" CalDAV account.
async fn remote_household(app: &Router) -> (String, String, String) {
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
    let secret = p.json["secret"].as_str().unwrap().to_string();
    let cals = send(app, "GET", "/api/calendars", Some(&bea), None).await;
    let family = cals.json[0]["id"].as_str().unwrap().to_string();
    (bea, secret, family)
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn caldav_accounts_sync_both_ways(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let base = serve(app.clone()).await;
    let t = owner(&app).await;
    let (bea, secret, bea_family) = remote_household(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/events",
        Some(&bea),
        Some(
            json!({"title": "Choir", "starts_at": "2026-12-16T18:00:00Z",
                    "ends_at": "2026-12-16T19:00:00Z", "calendar_id": bea_family,
                    "rrule": "FREQ=WEEKLY;COUNT=3", "reminders": [30]}),
        ),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);

    // Wrong password, then the server root (found through /.well-known/caldav).
    let r = connect_caldav(&app, &t, &base, "bea@example.com", "nope").await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    assert!(
        r.json["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("refused"),
        "{:?}",
        r.json
    );
    let r = connect_caldav(&app, &t, &base, "bea@example.com", &secret).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let account = r.json["calendar_account_id"].as_str().unwrap().to_string();
    let accounts = send(&app, "GET", "/api/calendar/accounts", Some(&t), None).await;
    assert!(
        accounts.json[0]["display"]
            .as_str()
            .unwrap()
            .starts_with("bea@example.com"),
        "{:?}",
        accounts.json
    );
    // The calendar app has no way in of its own any more.
    let r = send(
        &app,
        "POST",
        "/api/calendar/accounts/caldav",
        Some(&t),
        Some(json!({"url": base, "username": "bea@example.com", "password": secret})),
    )
    .await;
    assert!(matches!(r.status, 404 | 405), "{:?}", r.json);

    let remote = send(
        &app,
        "GET",
        &format!("/api/calendar/accounts/{account}/calendars"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(remote.status, 200, "{:?}", remote.json);
    let list = remote.json.as_array().unwrap();
    assert!(list.len() >= 2, "{list:?}");
    let fam = list.iter().find(|c| c["name"] == "Family").unwrap();
    assert_eq!(fam["writable"], true);
    assert_eq!(fam["calendar_id"], Value::Null);

    let r = send(
        &app,
        "POST",
        &format!("/api/calendar/accounts/{account}/calendars"),
        Some(&t),
        Some(json!({"remote_id": fam["remote_id"], "name": "Bea's family", "space": "family"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let cal = r.json["id"].as_str().unwrap().to_string();
    assert_eq!(r.json["source"], "caldav");
    assert_eq!(r.json["read_only"], false);
    assert_eq!(r.json["sync_error"], Value::Null, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        &format!("/api/calendar/accounts/{account}/calendars"),
        Some(&t),
        Some(json!({"remote_id": fam["remote_id"]})),
    )
    .await;
    assert_eq!(r.status, 409, "added once");

    // Bea's event came over with its repeat and reminder.
    assert_eq!(titles(&app, &t, &cal).await, ["Choir"]);
    let occ = send(
        &app,
        "GET",
        &format!("/api/events?from={FROM}&to={TO}&calendars={cal}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(occ.json.as_array().unwrap().len(), 3);
    let ev = send(
        &app,
        "GET",
        &format!("/api/events/{}", occ.json[0]["ref_id"].as_str().unwrap()),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(ev.json["reminders"], json!([30]));
    let choir = ev.json["id"].as_str().unwrap().to_string();

    // An event made here goes to Bea's calendar; so does a change.
    let r = send(
        &app,
        "POST",
        "/api/events",
        Some(&t),
        Some(
            json!({"title": "Dinner at Bea's", "starts_at": "2026-12-19T18:00:00Z",
                    "ends_at": "2026-12-19T21:00:00Z", "calendar_id": cal}),
        ),
    )
    .await;
    assert_eq!(r.status, 201);
    let dinner = r.json["id"].as_str().unwrap().to_string();
    sync(&app, &t, &account).await;
    assert_eq!(
        titles(&app, &bea, &bea_family).await,
        ["Choir", "Dinner at Bea's"]
    );
    let r = send(
        &app,
        "PATCH",
        &format!("/api/events/{dinner}"),
        Some(&t),
        Some(json!({"title": "Dinner at Bea's (bring wine)"})),
    )
    .await;
    assert_eq!(r.status, 200);
    sync(&app, &t, &account).await;
    assert_eq!(
        titles(&app, &bea, &bea_family).await,
        ["Choir", "Dinner at Bea's (bring wine)"]
    );

    // Both change Choir: Bea's (the provider's) version wins.
    let bea_choir = send(
        &app,
        "GET",
        &format!("/api/events?from={FROM}&to={TO}&calendars={bea_family}"),
        Some(&bea),
        None,
    )
    .await;
    let bea_choir = bea_choir
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["title"] == "Choir")
        .unwrap()["ref_id"]
        .as_str()
        .unwrap()
        .to_string();
    send(
        &app,
        "PATCH",
        &format!("/api/events/{bea_choir}"),
        Some(&bea),
        Some(json!({"title": "Choir (room 2)"})),
    )
    .await;
    send(
        &app,
        "PATCH",
        &format!("/api/events/{choir}"),
        Some(&t),
        Some(json!({"title": "Choir (mine)"})),
    )
    .await;
    sync(&app, &t, &account).await;
    assert_eq!(
        titles(&app, &t, &cal).await,
        ["Choir (room 2)", "Dinner at Bea's (bring wine)"]
    );
    assert_eq!(
        titles(&app, &bea, &bea_family).await,
        ["Choir (room 2)", "Dinner at Bea's (bring wine)"]
    );

    // Deleting here deletes there; Bea deleting deletes here.
    send(
        &app,
        "DELETE",
        &format!("/api/events/{dinner}"),
        Some(&t),
        None,
    )
    .await;
    sync(&app, &t, &account).await;
    assert_eq!(titles(&app, &bea, &bea_family).await, ["Choir (room 2)"]);
    send(
        &app,
        "DELETE",
        &format!("/api/events/{bea_choir}"),
        Some(&bea),
        None,
    )
    .await;
    sync(&app, &t, &account).await;
    assert!(titles(&app, &t, &cal).await.is_empty());

    // Disconnecting leaves Bea's calendar alone.
    send(
        &app,
        "POST",
        "/api/events",
        Some(&bea),
        Some(
            json!({"title": "Stays", "starts_at": "2026-12-20T10:00:00Z",
                    "ends_at": "2026-12-20T11:00:00Z", "calendar_id": bea_family}),
        ),
    )
    .await;
    sync(&app, &t, &account).await;
    assert_eq!(titles(&app, &t, &cal).await, ["Stays"]);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/calendar/accounts/{account}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    assert_eq!(titles(&app, &bea, &bea_family).await, ["Stays"]);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn accounts_are_their_members_and_family_needs_a_manager(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let base = serve(app.clone()).await;
    let t = owner(&app).await;
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str()).await;
    let ana = ana.json["token"].as_str().unwrap().to_string();
    let (_bea, secret, _) = remote_household(&app).await;

    let r = connect_caldav(
        &app,
        &ana,
        &format!("{base}/dav/"),
        "bea@example.com",
        &secret,
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let account = r.json["calendar_account_id"].as_str().unwrap().to_string();
    let remote = send(
        &app,
        "GET",
        &format!("/api/calendar/accounts/{account}/calendars"),
        Some(&ana),
        None,
    )
    .await;
    let rid = remote.json[0]["remote_id"].clone();

    // Ana's account is hers: the owner doesn't see or use it.
    let mine = send(&app, "GET", "/api/calendar/accounts", Some(&t), None).await;
    assert_eq!(mine.json, json!([]));
    let r = send(
        &app,
        "GET",
        &format!("/api/calendar/accounts/{account}/calendars"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 404);

    // A member adds it as her own, not as the Family's.
    let r = send(
        &app,
        "POST",
        &format!("/api/calendar/accounts/{account}/calendars"),
        Some(&ana),
        Some(json!({"remote_id": rid, "space": "family"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "POST",
        &format!("/api/calendar/accounts/{account}/calendars"),
        Some(&ana),
        Some(json!({"remote_id": rid})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert!(owner_of(&app, &ana, &r.json).await.is_string());

    // Google and Microsoft aren't set up here.
    let p = send(&app, "GET", "/api/calendar/providers", Some(&ana), None).await;
    assert_eq!(
        p.json,
        json!({"google": false, "microsoft": false, "zoom": false, "email": false})
    );
    let r = send(
        &app,
        "POST",
        "/api/calendar/oauth/google/start",
        Some(&ana),
        Some(json!({"server_url": base, "return_to": "http://localhost:7420/calendar"})),
    )
    .await;
    assert_eq!(r.status, 409, "not set up: {:?}", r.json);
}

// ---------------------------------------------------------------- Google

#[derive(Clone)]
struct GoogleMock {
    homy: String,
    basic: String,
    calendar_uuid: String,
    tokens_issued: Arc<Mutex<u32>>,
}

async fn google_token(State(g): State<GoogleMock>, body: String) -> Json<Value> {
    let mut n = g.tokens_issued.lock().unwrap();
    *n += 1;
    assert!(body.contains("client_secret=g-secret"), "{body}");
    if body.contains("grant_type=authorization_code") {
        assert!(
            body.contains("code=good-code") && body.contains("code_verifier="),
            "{body}"
        );
    }
    // The first token is already expired, so the next call refreshes it.
    Json(
        json!({"access_token": format!("g-{n}"), "refresh_token": "g-refresh",
                "expires_in": if *n == 1 { 0 } else { 3600 }}),
    )
}

fn bearer_ok(h: &HeaderMap) -> bool {
    h.get("authorization")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("Bearer g-"))
}

/// Google's CalDAV, played by Homy: requests are passed on with Bea's app password.
async fn google_caldav(
    State(g): State<GoogleMock>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !bearer_ok(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let path = uri.path();
    let target = if let Some(rest) = path.strip_prefix("/caldav/family%40group/events/") {
        format!("/dav/calendars/{}/{rest}", g.calendar_uuid)
    } else {
        path.to_string()
    };
    let client = reqwest::Client::new();
    let mut req = client
        .request(method, format!("{}{target}", g.homy))
        .header("authorization", &g.basic)
        .body(body.to_vec());
    for h in ["depth", "if-match", "if-none-match", "content-type"] {
        if let Some(v) = headers.get(h) {
            req = req.header(h, v.to_str().unwrap());
        }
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
    out
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn google_accounts_sign_in_and_sync_over_caldav(db: PgPool) {
    // Homy first (to play Google's CalDAV), then the Google stand-in, then the app using it.
    let (homy, _) = test_app_with_state(db.clone(), &[("HOMY_ALLOW_SIGNUP", "true")]);
    let homy_base = serve(homy.clone()).await;
    let t = owner(&homy).await;
    let (bea, secret, bea_family) = remote_household(&homy).await;
    send(
        &homy,
        "POST",
        "/api/events",
        Some(&bea),
        Some(json!({"title": "Swim", "starts_at": "2026-12-17T17:00:00Z",
                    "ends_at": "2026-12-17T18:00:00Z", "calendar_id": bea_family})),
    )
    .await;
    let mock = GoogleMock {
        homy: homy_base.clone(),
        basic: format!("Basic {}", B64.encode(format!("bea@example.com:{secret}"))),
        calendar_uuid: bea_family.clone(),
        tokens_issued: Arc::new(Mutex::new(0)),
    };
    let google = serve(
        Router::new()
            .route("/token", post(google_token))
            .route(
                "/userinfo",
                get(|h: HeaderMap| async move {
                    assert!(bearer_ok(&h));
                    Json(json!({"email": "bea@gmail.com"}))
                }),
            )
            .route(
                "/calendarList",
                get(|h: HeaderMap| async move {
                    if !bearer_ok(&h) {
                        return StatusCode::UNAUTHORIZED.into_response();
                    }
                    Json(json!({"items": [
                        {"id": "family@group", "summary": "Family", "backgroundColor": "#16a765", "accessRole": "owner"},
                        {"id": "holidays", "summary": "Holidays", "accessRole": "reader"},
                        {"id": "busy", "summary": "Busy", "accessRole": "freeBusyReader"}
                    ]}))
                    .into_response()
                }),
            )
            .route("/caldav/{*rest}", any(google_caldav))
            .route("/dav/{*rest}", any(google_caldav))
            .with_state(mock.clone()),
    )
    .await;
    let (app, _) = test_app_with_state(
        db,
        &[
            ("HOMY_GOOGLE_CLIENT_ID", "g-client"),
            ("HOMY_GOOGLE_CLIENT_SECRET", "g-secret"),
            ("HOMY_GOOGLE_AUTH_URL", &format!("{google}/auth")),
            ("HOMY_GOOGLE_TOKEN_URL", &format!("{google}/token")),
            ("HOMY_GOOGLE_USERINFO_URL", &format!("{google}/userinfo")),
            (
                "HOMY_GOOGLE_CALENDAR_LIST_URL",
                &format!("{google}/calendarList"),
            ),
            ("HOMY_GOOGLE_CALDAV_URL", &format!("{google}/caldav")),
        ],
    );
    let p = send(&app, "GET", "/api/calendar/providers", Some(&t), None).await;
    assert_eq!(p.json["google"], true);

    // Sign in: the provider page, then its redirect back with a code.
    let r = send(
        &app,
        "POST",
        "/api/calendar/oauth/google/start",
        Some(&t),
        Some(json!({"server_url": "https://homy.example.org",
                    "return_to": "https://homy.example.org/calendar"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let url = reqwest::Url::parse(r.json["url"].as_str().unwrap()).unwrap();
    let q: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(q["client_id"], "g-client");
    assert_eq!(
        q["redirect_uri"],
        "https://homy.example.org/api/calendar/oauth/callback"
    );
    assert_eq!(q["code_challenge_method"], "S256");
    assert!(q["scope"].contains("auth/calendar"));
    let state = q["state"].clone();

    let (status, _, _) = send_raw(
        &app,
        axum::http::Request::builder()
            .uri(format!(
                "/api/calendar/oauth/callback?state={state}&code=good-code"
            ))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, 303);
    let accounts = send(&app, "GET", "/api/calendar/accounts", Some(&t), None).await;
    assert_eq!(accounts.json[0]["provider"], "google");
    assert_eq!(accounts.json[0]["display"], "bea@gmail.com");
    let account = accounts.json[0]["id"].as_str().unwrap().to_string();
    // A state works once.
    let (status, _, _) = send_raw(
        &app,
        axum::http::Request::builder()
            .uri(format!(
                "/api/calendar/oauth/callback?state={state}&code=good-code"
            ))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, 404);
    // The page the system browser lands on when the app started the sign-in.
    let (status, _, body) = send_raw(
        &app,
        axum::http::Request::builder()
            .uri("/api/calendar/oauth/done?calendarError=%3Cb%3Enope")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, 200);
    let page = String::from_utf8_lossy(&body);
    assert!(
        page.contains("&lt;b&gt;nope") && !page.contains("<b>"),
        "{page}"
    );

    // Its calendars (free/busy-only left out); the expired token is refreshed on the way.
    let remote = send(
        &app,
        "GET",
        &format!("/api/calendar/accounts/{account}/calendars"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(remote.status, 200, "{:?}", remote.json);
    let names: Vec<&str> = remote
        .json
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Family", "Holidays"]);
    assert_eq!(remote.json[0]["color"], "green");
    assert_eq!(remote.json[1]["writable"], false);
    assert_eq!(
        *mock.tokens_issued.lock().unwrap(),
        2,
        "code, then a refresh"
    );

    let r = send(
        &app,
        "POST",
        &format!("/api/calendar/accounts/{account}/calendars"),
        Some(&t),
        Some(json!({"remote_id": "family@group"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["sync_error"], Value::Null, "{:?}", r.json);
    let cal = r.json["id"].as_str().unwrap().to_string();
    assert_eq!(titles(&app, &t, &cal).await, ["Swim"]);

    send(
        &app,
        "POST",
        "/api/events",
        Some(&t),
        Some(
            json!({"title": "Swim gala", "starts_at": "2026-12-18T17:00:00Z",
                    "ends_at": "2026-12-18T19:00:00Z", "calendar_id": cal}),
        ),
    )
    .await;
    sync(&app, &t, &account).await;
    assert_eq!(
        titles(&homy, &bea, &bea_family).await,
        ["Swim", "Swim gala"]
    );
}

// ---------------------------------------------------------------- Microsoft

#[derive(Clone, Default)]
struct Graph {
    events: Arc<Mutex<Vec<Value>>>,
    next: Arc<Mutex<u32>>,
}

fn graph_ok(h: &HeaderMap) -> bool {
    h.get("authorization")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v == "Bearer ms-token")
}

async fn graph_events(State(g): State<Graph>, h: HeaderMap) -> Response {
    if !graph_ok(&h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    Json(json!({"value": *g.events.lock().unwrap()})).into_response()
}

async fn graph_create(State(g): State<Graph>, h: HeaderMap, Json(mut e): Json<Value>) -> Response {
    if !graph_ok(&h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let mut n = g.next.lock().unwrap();
    *n += 1;
    e["id"] = json!(format!("ms-{n}"));
    e["changeKey"] = json!("v1");
    e["type"] = json!(if e["recurrence"].is_null() {
        "singleInstance"
    } else {
        "seriesMaster"
    });
    g.events.lock().unwrap().push(e.clone());
    (StatusCode::CREATED, Json(e)).into_response()
}

async fn graph_event(
    State(g): State<Graph>,
    Path(id): Path<String>,
    method: Method,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    if !graph_ok(&h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let mut events = g.events.lock().unwrap();
    let Some(i) = events.iter().position(|e| e["id"] == id.as_str()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if method == Method::DELETE {
        events.remove(i);
        return StatusCode::NO_CONTENT.into_response();
    }
    let patch: Value = serde_json::from_slice(&body).unwrap();
    for (k, v) in patch.as_object().unwrap() {
        events[i][k] = v.clone();
    }
    let n = events[i]["changeKey"]
        .as_str()
        .unwrap()
        .trim_start_matches('v')
        .parse::<u32>()
        .unwrap();
    events[i]["changeKey"] = json!(format!("v{}", n + 1));
    Json(events[i].clone()).into_response()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn microsoft_calendars_map_graph_events(db: PgPool) {
    let graph = Graph::default();
    graph.events.lock().unwrap().push(json!({
        "id": "ms-standup", "changeKey": "v1", "iCalUId": "standup-uid", "type": "seriesMaster",
        "subject": "Standup", "body": {"content": ""}, "location": {"displayName": "Teams"},
        "start": {"dateTime": "2026-12-14T08:00:00.0000000", "timeZone": "UTC"},
        "end": {"dateTime": "2026-12-14T08:15:00.0000000", "timeZone": "UTC"},
        "isAllDay": false, "originalStartTimeZone": "W. Europe Standard Time",
        "recurrence": {"pattern": {"type": "weekly", "interval": 1, "daysOfWeek": ["monday", "thursday"]},
                       "range": {"type": "endDate", "startDate": "2026-12-14", "endDate": "2026-12-31"}},
        "isReminderOn": true, "reminderMinutesBeforeStart": 5
    }));
    let ms = serve(
        Router::new()
            .route(
                "/token",
                post(|| async {
                    Json(json!({"access_token": "ms-token", "refresh_token": "r", "expires_in": 3600}))
                }),
            )
            .route(
                "/graph/me",
                get(|| async { Json(json!({"mail": "ana@contoso.com"})) }),
            )
            .route(
                "/graph/me/calendars",
                get(|h: HeaderMap| async move {
                    if !graph_ok(&h) {
                        return StatusCode::UNAUTHORIZED.into_response();
                    }
                    Json(json!({"value": [{"id": "work", "name": "Work", "hexColor": "#e74856", "canEdit": true}]}))
                        .into_response()
                }),
            )
            .route("/graph/me/calendars/work/events", get(graph_events).post(graph_create))
            .route("/graph/me/events/{id}", any(graph_event))
            .with_state(graph.clone()),
    )
    .await;
    let (app, _) = test_app_with_state(
        db,
        &[
            ("HOMY_MICROSOFT_CLIENT_ID", "ms-client"),
            ("HOMY_MICROSOFT_CLIENT_SECRET", "ms-secret"),
            ("HOMY_MICROSOFT_TOKEN_URL", &format!("{ms}/token")),
            ("HOMY_MICROSOFT_GRAPH_URL", &format!("{ms}/graph")),
        ],
    );
    let t = owner(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/calendar/oauth/microsoft/start",
        Some(&t),
        Some(json!({"server_url": "https://homy.example.org", "return_to": "homy://calendar"})),
    )
    .await;
    let url = reqwest::Url::parse(r.json["url"].as_str().unwrap()).unwrap();
    let state = url
        .query_pairs()
        .find(|(k, _)| k == "state")
        .unwrap()
        .1
        .into_owned();
    let (status, _, _) = send_raw(
        &app,
        axum::http::Request::builder()
            .uri(format!("/api/calendar/oauth/callback?state={state}&code=c"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, 303);
    let accounts = send(&app, "GET", "/api/calendar/accounts", Some(&t), None).await;
    assert_eq!(accounts.json[0]["display"], "ana@contoso.com");
    let account = accounts.json[0]["id"].as_str().unwrap().to_string();

    let r = send(
        &app,
        "POST",
        &format!("/api/calendar/accounts/{account}/calendars"),
        Some(&t),
        Some(json!({"remote_id": "work"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["color"], "red");
    assert_eq!(r.json["sync_error"], Value::Null, "{:?}", r.json);
    let cal = r.json["id"].as_str().unwrap().to_string();

    // The weekly series, Mondays and Thursdays until the 31st: 6 occurrences in the window.
    let occ = send(
        &app,
        "GET",
        &format!("/api/events?from={FROM}&to={TO}&calendars={cal}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(occ.json.as_array().unwrap().len(), 6, "{:?}", occ.json);
    let ev = send(
        &app,
        "GET",
        &format!("/api/events/{}", occ.json[0]["ref_id"].as_str().unwrap()),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(ev.json["location"], "Teams");
    assert_eq!(ev.json["reminders"], json!([5]));
    assert_eq!(ev.json["tz"], "Europe/Zurich");
    let standup = ev.json["id"].as_str().unwrap().to_string();

    // Homy's changes become Graph calls.
    send(
        &app,
        "POST",
        "/api/events",
        Some(&t),
        Some(
            json!({"title": "Review", "starts_at": "2026-12-22T13:00:00Z",
                    "ends_at": "2026-12-22T14:00:00Z", "calendar_id": cal,
                    "rrule": "FREQ=MONTHLY;BYDAY=-1TU"}),
        ),
    )
    .await;
    send(
        &app,
        "PATCH",
        &format!("/api/events/{standup}"),
        Some(&t),
        Some(json!({"title": "Standup (short)"})),
    )
    .await;
    sync(&app, &t, &account).await;
    {
        let events = graph.events.lock().unwrap();
        let review = events.iter().find(|e| e["subject"] == "Review").unwrap();
        assert_eq!(review["recurrence"]["pattern"]["type"], "relativeMonthly");
        assert_eq!(review["recurrence"]["pattern"]["index"], "last");
        assert_eq!(review["start"]["dateTime"], "2026-12-22T13:00:00");
        let s = events.iter().find(|e| e["id"] == "ms-standup").unwrap();
        assert_eq!(s["subject"], "Standup (short)");
        assert_eq!(s["changeKey"], "v2");
    }
    // Nothing changes back on the next read: Homy keeps the provider's versions.
    sync(&app, &t, &account).await;
    assert_eq!(titles(&app, &t, &cal).await, ["Review", "Standup (short)"]);

    send(
        &app,
        "DELETE",
        &format!("/api/events/{standup}"),
        Some(&t),
        None,
    )
    .await;
    sync(&app, &t, &account).await;
    assert!(
        graph
            .events
            .lock()
            .unwrap()
            .iter()
            .all(|e| e["id"] != "ms-standup")
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn private_addresses_follow_the_installation_setting(db: PgPool) {
    let base = serve(Router::new().route(
        "/school.ics",
        get(|| async {
            (
                [("content-type", "text/calendar")],
                vcal(&vevent("a", "Trip", "20261214T080000Z", "")),
            )
        }),
    ))
    .await;
    let app = test_app(db);
    let t = owner(&app).await; // the first user is an installation admin
    let r = send(
        &app,
        "PATCH",
        "/api/instance/settings",
        Some(&t),
        Some(json!({"storage_private_networks": false})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);

    let r = send(
        &app,
        "POST",
        "/api/calendar/accounts/ics",
        Some(&t),
        Some(json!({"url": format!("{base}/school.ics"), "name": "School"})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    assert!(
        r.json["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("private network"),
        "{:?}",
        r.json
    );
    let r = connect_caldav(&app, &t, &format!("{base}/dav/"), "a", "b").await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    assert_eq!(
        send(&app, "GET", "/api/calendar/accounts", Some(&t), None)
            .await
            .json,
        json!([])
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn installation_sign_in_clients_serve_calendars(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let r = send(&app, "GET", "/api/calendar/providers", Some(&t), None).await;
    assert_eq!(
        r.json,
        json!({"google": false, "microsoft": false, "zoom": false, "email": false})
    );
    let start = json!({"server_url": "https://homy.example.org", "return_to": "https://homy.example.org/calendar"});
    let r = send(
        &app,
        "POST",
        "/api/calendar/oauth/microsoft/start",
        Some(&t),
        Some(start.clone()),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json);

    // The client an admin registered for connected accounts, with its tenant.
    let r = send(
        &app,
        "PUT",
        "/api/instance/connections/microsoft/client",
        Some(&t),
        Some(json!({"client_id": "ms-client", "client_secret": "s3cret", "tenant": "consumers"})),
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);
    let r = send(&app, "GET", "/api/calendar/providers", Some(&t), None).await;
    assert_eq!(
        r.json,
        json!({"google": false, "microsoft": true, "zoom": false, "email": false})
    );
    let r = send(
        &app,
        "POST",
        "/api/calendar/oauth/microsoft/start",
        Some(&t),
        Some(start),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let url = r.json["url"].as_str().unwrap();
    assert!(
        url.starts_with("https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize?"),
        "{url}"
    );
    assert!(url.contains("client_id=ms-client"), "{url}");
}
