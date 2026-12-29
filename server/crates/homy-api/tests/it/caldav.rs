use crate::common;
use axum::{
    Router,
    body::Body,
    extract::{Path, State},
    http::Request,
    routing::post,
};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;
use uuid::Uuid;

struct Dav {
    status: u16,
    etag: Option<String>,
    location: Option<String>,
    body: String,
}

async fn dav(
    app: &Router,
    method: &str,
    path: &str,
    auth: &(String, String),
    headers: &[(&str, &str)],
    body: &str,
) -> Dav {
    let mut req = Request::builder().method(method).uri(path).header(
        "authorization",
        format!("Basic {}", B64.encode(format!("{}:{}", auth.0, auth.1))),
    );
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let resp = app
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let h = |n: &str| {
        resp.headers()
            .get(n)
            .map(|v| v.to_str().unwrap().to_string())
    };
    let (etag, location) = (h("etag"), h("location"));
    let status = resp.status().as_u16();
    let bytes = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .unwrap()
        .to_bytes();
    Dav {
        status,
        etag,
        location,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    }
}

/// An app password for `token`'s member, with their email.
async fn app_password(app: &Router, token: &str, email: &str) -> (String, String) {
    let r = send(
        app,
        "POST",
        "/api/calendar/app-passwords",
        Some(token),
        Some(json!({"name": "iPhone"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    (
        email.to_string(),
        r.json["secret"].as_str().unwrap().to_string(),
    )
}

fn ics(uid: &str, summary: &str, extra: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Apple Inc.//iOS 18//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\n\
DTSTAMP:20261201T100000Z\r\nDTSTART;TZID=Europe/Zurich:20261210T170000\r\nDTEND;TZID=Europe/Zurich:20261210T180000\r\n\
SUMMARY:{summary}\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

const PROPFIND_CALS: &str = r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:" xmlns:cs="http://calendarserver.org/ns/" xmlns:c="urn:ietf:params:xml:ns:caldav">
<d:prop><d:displayname/><d:resourcetype/><cs:getctag/><d:sync-token/><c:supported-calendar-component-set/><d:current-user-privilege-set/></d:prop></d:propfind>"#;

fn sync_body(token: &str) -> String {
    format!(
        r#"<d:sync-collection xmlns:d="DAV:"><d:sync-token>{token}</d:sync-token><d:sync-level>1</d:sync-level><d:prop><d:getetag/></d:prop></d:sync-collection>"#
    )
}

fn token_of(body: &str) -> String {
    let s = body.split("<d:sync-token>").last().unwrap();
    s.split("</d:sync-token>").next().unwrap().to_string()
}

const RANGE: &str = "/api/events?from=2026-12-01&to=2026-12-31&tz=Europe/Zurich";

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn caldav_discovery_objects_and_sync(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let cals = send(&app, "GET", "/api/calendars", Some(&t), None).await;
    let family = cals.json[0]["id"].as_str().unwrap().to_string();
    let me = app_password(&app, &t, "owner@example.com").await;

    // App passwords only work for CalDAV, and only with the right email.
    let r = send(&app, "GET", "/api/calendars", Some(&me.1), None).await;
    assert_eq!(r.status, 401);
    let r = dav(
        &app,
        "PROPFIND",
        "/dav/",
        &("ana@example.com".into(), me.1.clone()),
        &[],
        "",
    )
    .await;
    assert_eq!(r.status, 401);
    let api = send(
        &app,
        "POST",
        "/api/tokens",
        Some(&t),
        Some(json!({"name": "agent"})),
    )
    .await;
    let api = api.json["secret"].as_str().unwrap().to_string();
    let r = dav(&app, "PROPFIND", "/dav/", &(me.0.clone(), api), &[], "").await;
    assert_eq!(r.status, 401);
    // App passwords are listed apart from API tokens.
    let r = send(&app, "GET", "/api/tokens", Some(&t), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 1);
    let r = send(&app, "GET", "/api/calendar/app-passwords", Some(&t), None).await;
    assert_eq!(r.json[0]["name"], "iPhone");

    // Discovery: well-known → principal → home → calendars.
    let r = dav(&app, "PROPFIND", "/.well-known/caldav", &me, &[], "").await;
    assert_eq!((r.status, r.location.as_deref()), (308, Some("/dav/")));
    let r = dav(&app, "PROPFIND", "/dav/", &me, &[("Depth", "0")],
        r#"<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:current-user-principal/><c:calendar-home-set/><c:calendar-user-address-set/><c:schedule-inbox-URL/></d:prop></d:propfind>"#).await;
    assert_eq!(r.status, 207, "{}", r.body);
    assert!(
        r.body
            .contains("<d:current-user-principal><d:href>/dav/principal/</d:href>")
    );
    assert!(
        r.body
            .contains("<c:calendar-home-set><d:href>/dav/calendars/</d:href>")
    );
    assert!(r.body.contains("mailto:owner@example.com"));
    assert!(
        r.body
            .contains("<c:schedule-inbox-URL/></d:prop><d:status>HTTP/1.1 404"),
        "{}",
        r.body
    );
    let r = dav(
        &app,
        "PROPFIND",
        "/dav/calendars/",
        &me,
        &[("Depth", "1")],
        PROPFIND_CALS,
    )
    .await;
    assert_eq!(r.status, 207, "{}", r.body);
    assert!(
        r.body
            .contains(&format!("<d:href>/dav/calendars/{family}/</d:href>"))
    );
    assert!(r.body.contains("<d:displayname>Family</d:displayname>"));
    assert!(r.body.contains("<d:displayname>Personal</d:displayname>"));
    assert!(r.body.contains("<c:comp name=\"VEVENT\"/>"));
    // Members may add events to Family calendars but only managers rename them.
    assert!(r.body.contains("<d:write-properties/>"));

    // A phone adds an event: it is in the app's range.
    let cal = format!("/dav/calendars/{family}/");
    let r = dav(
        &app,
        "PROPFIND",
        &cal,
        &me,
        &[("Depth", "0")],
        PROPFIND_CALS,
    )
    .await;
    let first_token = token_of(&r.body);
    let href = format!("{cal}ABC-123.ics");
    let body = ics(
        "ABC-123",
        "Swim",
        "X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:AUTOMATIC\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT30M\r\nEND:VALARM\r\n",
    );
    let r = dav(&app, "PUT", &href, &me, &[("If-None-Match", "*")], &body).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let etag = r.etag.unwrap();
    let r = dav(&app, "PUT", &href, &me, &[("If-None-Match", "*")], &body).await;
    assert_eq!(r.status, 412);
    let range = send(&app, "GET", RANGE, Some(&t), None).await;
    let ev = range
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["title"] == "Swim")
        .unwrap()
        .clone();
    assert_eq!(ev["starts_at"], "2026-12-10T16:00:00Z");
    let id = ev["ref_id"].as_str().unwrap().to_string();
    let e = send(&app, "GET", &format!("/api/events/{id}"), Some(&t), None).await;
    assert_eq!(e.json["reminders"], json!([30]));

    // What it sent comes back as sent.
    let r = dav(&app, "GET", &href, &me, &[], "").await;
    assert_eq!((r.status, r.etag.as_deref()), (200, Some(etag.as_str())));
    assert!(
        r.body
            .contains("X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:AUTOMATIC"),
        "{}",
        r.body
    );

    // A stale ETag is refused; the current one updates.
    let r = dav(
        &app,
        "PUT",
        &href,
        &me,
        &[("If-Match", "\"999999\"")],
        &ics("ABC-123", "Swim!", ""),
    )
    .await;
    assert_eq!(r.status, 412);
    let r = dav(
        &app,
        "PUT",
        &href,
        &me,
        &[("If-Match", &etag)],
        &ics("ABC-123", "Swimming", ""),
    )
    .await;
    assert_eq!(r.status, 204, "{}", r.body);
    let etag2 = r.etag.unwrap();
    assert_ne!(etag, etag2);
    // The same UID under another name clashes.
    let r = dav(
        &app,
        "PUT",
        &format!("{cal}other.ics"),
        &me,
        &[],
        &ics("ABC-123", "Dup", ""),
    )
    .await;
    assert_eq!(r.status, 409);

    // Sync: the new event since the first token.
    let r = dav(&app, "REPORT", &cal, &me, &[], &sync_body(&first_token)).await;
    assert_eq!(r.status, 207, "{}", r.body);
    assert!(
        r.body.contains("ABC-123.ics") && r.body.contains(&etag2),
        "{}",
        r.body
    );
    let token2 = token_of(&r.body);

    // An edit in Homy shows up in the next sync, with a new ETag and generated data.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/events/{id}"),
        Some(&t),
        Some(json!({"title": "Swim (Léa)"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = dav(&app, "REPORT", &cal, &me, &[], &sync_body(&token2)).await;
    assert!(r.body.contains("ABC-123.ics"));
    assert!(!r.body.contains(&etag2));
    let token3 = token_of(&r.body);
    let r = dav(&app, "REPORT", &cal, &me, &[],
        &format!(r#"<c:calendar-multiget xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:getetag/><c:calendar-data/></d:prop><d:href>{href}</d:href><d:href>{cal}missing.ics</d:href></c:calendar-multiget>"#)).await;
    assert_eq!(r.status, 207);
    assert!(r.body.contains("SUMMARY:Swim (Léa)"), "{}", r.body);
    assert!(
        r.body
            .contains("missing.ics</d:href><d:status>HTTP/1.1 404")
    );

    // An event added in Homy appears too; a delete on the phone reaches Homy.
    send(
        &app,
        "POST",
        "/api/events",
        Some(&t),
        Some(json!({
            "title": "Dentist", "starts_at": "2026-12-12T09:00:00Z", "space": "family"
        })),
    )
    .await;
    let r = dav(&app, "REPORT", &cal, &me, &[], &sync_body(&token3)).await;
    assert!(
        r.body.contains(".ics</d:href>") && !r.body.contains("ABC-123"),
        "{}",
        r.body
    );
    let token4 = token_of(&r.body);
    let r = dav(
        &app,
        "DELETE",
        &href,
        &me,
        &[("If-Match", "\"999999\"")],
        "",
    )
    .await;
    assert_eq!(r.status, 412);
    let r = dav(&app, "DELETE", &href, &me, &[], "").await;
    assert_eq!(r.status, 204);
    let r = dav(&app, "REPORT", &cal, &me, &[], &sync_body(&token4)).await;
    assert!(
        r.body
            .contains("ABC-123.ics</d:href><d:status>HTTP/1.1 404"),
        "{}",
        r.body
    );
    let range = send(&app, "GET", RANGE, Some(&t), None).await;
    assert!(!range.json.to_string().contains("Swim"));
    // A token from nowhere is refused.
    let r = dav(
        &app,
        "REPORT",
        &cal,
        &me,
        &[],
        &sync_body("http://homy.app/ns/sync/999999"),
    )
    .await;
    assert_eq!(r.status, 403);
    assert!(r.body.contains("valid-sync-token"));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn caldav_spaces_overrides_and_calendars(db: PgPool) {
    let app = test_app(db);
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
    let ana_dav = app_password(&app, &ana, "ana@example.com").await;
    let me = app_password(&app, &t, "owner@example.com").await;
    let cals = send(&app, "GET", "/api/calendars", Some(&ana), None).await;
    let ana_personal = cals
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Personal")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let family = cals.json[0]["id"].as_str().unwrap().to_string();

    // Someone else's private calendar doesn't exist for the owner.
    let r = dav(
        &app,
        "PROPFIND",
        &format!("/dav/calendars/{ana_personal}/"),
        &me,
        &[("Depth", "0")],
        "",
    )
    .await;
    assert_eq!(r.status, 404);
    let r = dav(
        &app,
        "PUT",
        &format!("/dav/calendars/{ana_personal}/x.ics"),
        &me,
        &[],
        &ics("x", "X", ""),
    )
    .await;
    assert_eq!(r.status, 404);

    // A weekly series with one occurrence moved by an hour on the phone.
    let series = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:swim\r\n\
DTSTART;TZID=Europe/Zurich:20261203T170000\r\nDTEND;TZID=Europe/Zurich:20261203T180000\r\nSUMMARY:Swim\r\nRRULE:FREQ=WEEKLY\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:swim\r\nRECURRENCE-ID;TZID=Europe/Zurich:20261210T170000\r\n\
DTSTART;TZID=Europe/Zurich:20261210T180000\r\nDTEND;TZID=Europe/Zurich:20261210T190000\r\nSUMMARY:Swim (late)\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let href = format!("/dav/calendars/{ana_personal}/swim.ics");
    let r = dav(&app, "PUT", &href, &ana_dav, &[], series).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let range = send(&app, "GET", RANGE, Some(&ana), None).await;
    let swims: Vec<(String, String)> = range
        .json
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["title"].as_str().unwrap().starts_with("Swim"))
        .map(|o| {
            (
                o["title"].as_str().unwrap().into(),
                o["starts_at"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        swims[1],
        (
            "Swim (late)".to_string(),
            "2026-12-10T17:00:00Z".to_string()
        )
    );
    assert!(
        !swims.iter().any(|s| s.1 == "2026-12-10T16:00:00Z"),
        "{swims:?}"
    );
    assert_eq!(swims.len(), 5, "{swims:?}");
    // Only the changed occurrence is on its own: it can't leave the series' calendar.
    for o in range.json.as_array().unwrap() {
        assert_eq!(o["detached"], o["title"] == "Swim (late)", "{o}");
    }
    // The object is served whole, with its changed occurrence.
    let r = dav(&app, "GET", &href, &ana_dav, &[], "").await;
    assert!(
        r.body
            .contains("RECURRENCE-ID;TZID=Europe/Zurich:20261210T170000")
    );
    assert_eq!(r.body.matches("BEGIN:VEVENT").count(), 2);

    // Deleting the changed occurrence in Homy skips it.
    let late = range
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["title"] == "Swim (late)")
        .unwrap()["ref_id"]
        .as_str()
        .unwrap()
        .to_string();
    let r = send(
        &app,
        "DELETE",
        &format!("/api/events/{late}"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let range = send(&app, "GET", RANGE, Some(&ana), None).await;
    let n = range
        .json
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["title"].as_str().unwrap().starts_with("Swim"))
        .count();
    assert_eq!(n, 4);
    let r = dav(&app, "GET", &href, &ana_dav, &[], "").await;
    assert!(
        r.body.contains("EXDATE;TZID=Europe/Zurich:20261210T170000"),
        "{}",
        r.body
    );

    // MKCALENDAR makes a calendar in the member's own space; PROPPATCH renames and recolors it.
    let new_id = Uuid::now_v7();
    let r = dav(&app, "MKCALENDAR", &format!("/dav/calendars/{new_id}/"), &ana_dav, &[],
        r#"<c:mkcalendar xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:a="http://apple.com/ns/ical/"><d:set><d:prop><d:displayname>Gym</d:displayname><a:calendar-color>#14B8A6FF</a:calendar-color></d:prop></d:set></c:mkcalendar>"#).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let r = dav(&app, "PROPPATCH", &format!("/dav/calendars/{new_id}/"), &ana_dav, &[],
        r#"<d:propertyupdate xmlns:d="DAV:" xmlns:a="http://apple.com/ns/ical/"><d:set><d:prop><d:displayname>Gym &amp; pool</d:displayname><a:calendar-color>#EF4444</a:calendar-color></d:prop></d:set></d:propertyupdate>"#).await;
    assert_eq!(r.status, 207, "{}", r.body);
    assert!(r.body.contains("200 OK"));
    let cals = send(&app, "GET", "/api/calendars", Some(&ana), None).await;
    let gym = cals
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == new_id.to_string())
        .unwrap();
    assert_eq!(
        (gym["name"].as_str(), gym["color"].as_str()),
        (Some("Gym & pool"), Some("red"))
    );
    assert!(owner_of(&app, &ana, gym).await.is_string());

    // A member can't rename a Family calendar over CalDAV, but can add to it.
    let r = dav(&app, "PROPPATCH", &format!("/dav/calendars/{family}/"), &ana_dav, &[],
        r#"<d:propertyupdate xmlns:d="DAV:"><d:set><d:prop><d:displayname>Mine</d:displayname></d:prop></d:set></d:propertyupdate>"#).await;
    assert!(r.body.contains("403 Forbidden"), "{}", r.body);
    let r = dav(
        &app,
        "PUT",
        &format!("/dav/calendars/{family}/f.ics"),
        &ana_dav,
        &[],
        &ics("f", "Family dinner", ""),
    )
    .await;
    assert_eq!(r.status, 201);

    // With Calendar off, CalDAV is gone.
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&t),
        Some(json!({"enabled": ["contacts"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = dav(
        &app,
        "PROPFIND",
        "/dav/calendars/",
        &ana_dav,
        &[("Depth", "1")],
        "",
    )
    .await;
    assert_eq!(r.status, 404);
}

pub(crate) type Sent = Arc<Mutex<Vec<Value>>>;

pub(crate) async fn fake_telegram(sent: Sent) -> String {
    async fn method(
        State(sent): State<Sent>,
        Path((_bot, method)): Path<(String, String)>,
        body: axum::Json<Value>,
    ) -> axum::Json<Value> {
        let result = match method.as_str() {
            "getMe" => json!({"id": 1, "is_bot": true, "username": "homy_test_bot"}),
            "sendMessage" => {
                sent.lock().unwrap().push(body.0.clone());
                json!({"message_id": 1})
            }
            _ => json!(true),
        };
        axum::Json(json!({"ok": true, "result": result}))
    }
    let app = Router::new()
        .route("/{bot}/{method}", post(method))
        .with_state(sent);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn reminders_go_to_chats_once(db: PgPool) {
    let sent: Sent = Default::default();
    let tg = fake_telegram(sent.clone()).await;
    let (app, state) = test_app_with_state(db.clone(), &[("HOMY_TELEGRAM_API", &tg)]);
    let t = owner(&app).await;
    let r = send(
        &app,
        "PUT",
        "/api/channels/telegram",
        Some(&t),
        Some(json!({"token": "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZ"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let me = send(&app, "GET", "/api/me", Some(&t), None).await;
    let hid: Uuid = me.json["current_household_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let uid: Uuid = me.json["user"]["id"].as_str().unwrap().parse().unwrap();
    sqlx::query(
        "INSERT INTO channel_links (id, household_id, user_id, channel, external_id, lang, tz)
                 VALUES ($1, $2, $3, 'telegram', '4242', 'en', 'Europe/Zurich')",
    )
    .bind(Uuid::now_v7())
    .bind(hid)
    .bind(uid)
    .execute(&db)
    .await
    .unwrap();

    // Reminders are checked, and a calendar's defaults apply to new events.
    let r = send(
        &app,
        "POST",
        "/api/events",
        Some(&t),
        Some(json!({
            "title": "Bad", "starts_at": "2026-12-10T10:00:00Z", "reminders": [1, 2, 3, 4, 5, 6]
        })),
    )
    .await;
    assert_eq!(r.status, 400);
    let cal = send(
        &app,
        "POST",
        "/api/calendars",
        Some(&t),
        Some(json!({"name": "Work", "default_reminders": [10]})),
    )
    .await;
    let cal = cal.json["id"].as_str().unwrap().to_string();
    let start = chrono::Utc::now() + chrono::Duration::minutes(15);
    let r = send(
        &app,
        "POST",
        "/api/events",
        Some(&t),
        Some(json!({
            "title": "Standup", "starts_at": start, "calendar_id": cal
        })),
    )
    .await;
    assert_eq!(r.json["reminders"], json!([10]));
    let r = send(
        &app,
        "POST",
        "/api/events",
        Some(&t),
        Some(json!({
            "title": "Call the plumber", "starts_at": start, "reminders": [15], "location": "Home"
        })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);

    let apis = &state.config.channels;
    let now = chrono::Utc::now();
    let (a, b) = tokio::join!(
        homy_core::calendar::reminders::run_due(&db, apis, now),
        homy_core::calendar::reminders::run_due(&db, apis, now)
    );
    assert_eq!(a.unwrap() + b.unwrap(), 1);
    {
        let sent = sent.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0]["chat_id"], "4242");
        let text = sent[0]["text"].as_str().unwrap();
        assert!(
            text.contains("Call the plumber") && text.contains("Home"),
            "{text}"
        );
    }
    assert_eq!(
        homy_core::calendar::reminders::run_due(&db, apis, now)
            .await
            .unwrap(),
        0
    );
    // Five minutes later the 10-minute reminder of Standup is due.
    let later = now + chrono::Duration::minutes(5) + chrono::Duration::seconds(5);
    assert_eq!(
        homy_core::calendar::reminders::run_due(&db, apis, later)
            .await
            .unwrap(),
        1
    );
}

/// GET a path without a session; status and body.
async fn get_plain(app: &Router, path: &str) -> (u16, String) {
    let (status, _ct, body) = send_raw(
        app,
        Request::builder().uri(path).body(Body::empty()).unwrap(),
    )
    .await;
    (status, String::from_utf8_lossy(&body).into_owned())
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn apple_profile_links_work_once(db: PgPool) {
    let app = test_app(db.clone());
    let t = owner(&app).await;
    let new = |server: &str| json!({"name": "Ana's iPhone", "server_url": server});

    // The server address must be http(s).
    let r = send(
        &app,
        "POST",
        "/api/calendar/devices/profile",
        Some(&t),
        Some(new("homy.local")),
    )
    .await;
    assert_eq!(r.status, 400);

    let r = send(
        &app,
        "POST",
        "/api/calendar/devices/profile",
        Some(&t),
        Some(new("https://homy.example.org:8443/")),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let path = r.json["path"].as_str().unwrap().to_string();
    assert!(path.starts_with("/api/calendar/profile/") && path.ends_with(".mobileconfig"));
    let passwords = send(&app, "GET", "/api/calendar/app-passwords", Some(&t), None).await;
    assert_eq!(
        passwords.json.as_array().unwrap().len(),
        0,
        "made on download"
    );

    // Opened without a session: a CalDAV account with a working app password.
    let (status, body) = get_plain(&app, &path).await;
    assert_eq!(status, 200);
    assert!(body.contains("<string>com.apple.caldav.account</string>"));
    assert!(body.contains("<string>homy.example.org</string>"));
    assert!(body.contains("<integer>8443</integer>"));
    assert!(body.contains("<string>owner@example.com</string>"));
    let secret = body
        .split("<key>CalDAVPassword</key>")
        .nth(1)
        .and_then(|s| s.split("<string>").nth(1))
        .and_then(|s| s.split("</string>").next())
        .unwrap()
        .to_string();
    let r = dav(
        &app,
        "PROPFIND",
        "/dav/",
        &("owner@example.com".into(), secret),
        &[("depth", "0")],
        "",
    )
    .await;
    assert_eq!(r.status, 207);
    let passwords = send(&app, "GET", "/api/calendar/app-passwords", Some(&t), None).await;
    assert_eq!(passwords.json[0]["name"], "Ana's iPhone");

    // Once only.
    assert_eq!(get_plain(&app, &path).await.0, 404);
    assert_eq!(
        get_plain(&app, "/api/calendar/profile/hcp_nope.mobileconfig")
            .await
            .0,
        404
    );

    // Expired links and links of a member without Calendar or Contacts don't work either.
    let r = send(
        &app,
        "POST",
        "/api/calendar/devices/profile",
        Some(&t),
        Some(new("https://homy.example.org")),
    )
    .await;
    let expired = r.json["path"].as_str().unwrap().to_string();
    sqlx::query("UPDATE calendar_profile_links SET expires_at = now() - interval '1 minute' WHERE used_at IS NULL")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(get_plain(&app, &expired).await.0, 404);

    let r = send(
        &app,
        "POST",
        "/api/calendar/devices/profile",
        Some(&t),
        Some(new("https://homy.example.org")),
    )
    .await;
    let off = r.json["path"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&t),
        Some(json!({"enabled": ["shopping"]})),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    assert_eq!(get_plain(&app, &off).await.0, 404);
    let passwords = send(&app, "GET", "/api/calendar/app-passwords", Some(&t), None).await;
    assert_eq!(passwords.status, 404, "Calendar is off");
}
