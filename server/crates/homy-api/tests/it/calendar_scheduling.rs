use crate::common;
use axum::{Router, body::Body, http::Request};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// The owner and an adult member (ana@example.com); their tokens.
async fn pair(app: &Router) -> (String, String) {
    let t = owner(app).await;
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let r = register(app, "ana@example.com", inv.json["code"].as_str()).await;
    (t, r.json["token"].as_str().unwrap().to_string())
}

async fn event(app: &Router, t: &str, body: Value) -> Value {
    let r = send(app, "POST", "/api/events", Some(t), Some(body)).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json
}

fn guest<'a>(ev: &'a Value, email: &str) -> &'a Value {
    ev["guests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["email"] == email)
        .unwrap_or_else(|| panic!("no guest {email} in {ev}"))
}

const RANGE: &str = "/api/events?from=2027-01-01&to=2027-01-31";

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn members_see_invitations_and_answer(db: PgPool) {
    let app = test_app(db);
    let (t, ana) = pair(&app).await;
    let ev = event(
        &app,
        &t,
        json!({"title": "Planning", "space": "mine", "starts_at": "2027-01-12T09:00:00Z",
               "ends_at": "2027-01-12T10:00:00Z",
               "guests": [{"email": "Ana@Example.com"}, {"email": "zoe@outside.test", "name": "Zoé"},
                          {"email": "owner@example.com"}]}),
    )
    .await;
    let id = ev["id"].as_str().unwrap();
    // The organizer is the member, not a guest; members are matched by email.
    assert_eq!(ev["organizer_email"], "owner@example.com");
    assert_eq!(ev["guests"].as_array().unwrap().len(), 2);
    assert!(guest(&ev, "ana@example.com")["user_id"].is_string());
    assert_eq!(guest(&ev, "zoe@outside.test")["name"], "Zoé");
    assert_eq!(guest(&ev, "zoe@outside.test")["partstat"], "needs-action");

    // Ana sees the private event she's invited to, and her invitations.
    let r = send(&app, "GET", "/api/calendar/invitations", Some(&ana), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 1, "{:?}", r.json);
    let r = send(&app, "GET", RANGE, Some(&ana), None).await;
    let occ = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["title"] == "Planning")
        .expect("invited event in range");
    assert_eq!(occ["invited"], true);
    let r = send(&app, "GET", &format!("/api/events/{id}"), Some(&ana), None).await;
    assert_eq!(r.status, 200);
    // She can't change it.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/events/{id}"),
        Some(&ana),
        Some(json!({"title": "Mine now"})),
    )
    .await;
    assert_eq!(r.status, 404);

    let r = send(
        &app,
        "POST",
        &format!("/api/events/{id}/answer"),
        Some(&ana),
        Some(json!({"answer": "maybe"})),
    )
    .await;
    assert_eq!(r.status, 400);
    let r = send(
        &app,
        "POST",
        &format!("/api/events/{id}/answer"),
        Some(&ana),
        Some(json!({"answer": "accepted"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(&app, "GET", "/api/calendar/invitations", Some(&ana), None).await;
    assert_eq!(r.json, json!([]));
    let r = send(&app, "GET", &format!("/api/events/{id}"), Some(&t), None).await;
    assert_eq!(guest(&r.json, "ana@example.com")["partstat"], "accepted");

    // Declining hides it from her calendar.
    send(
        &app,
        "POST",
        &format!("/api/events/{id}/answer"),
        Some(&ana),
        Some(json!({"answer": "declined"})),
    )
    .await;
    let r = send(&app, "GET", RANGE, Some(&ana), None).await;
    assert!(
        !r.json
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o["title"] == "Planning")
    );

    // Someone who isn't invited answers nothing.
    let r = send(
        &app,
        "POST",
        &format!("/api/events/{id}/answer"),
        Some(&t),
        Some(json!({"answer": "accepted"})),
    )
    .await;
    assert_eq!(r.status, 404);
}

async fn attendee_id(db: &PgPool, event: &str, email: &str) -> Uuid {
    sqlx::query_scalar("SELECT id FROM event_attendees WHERE event_id = $1 AND email = $2")
        .bind(event.parse::<Uuid>().unwrap())
        .bind(email)
        .fetch_one(db)
        .await
        .unwrap()
}

async fn form(app: &Router, uri: &str, body: &str) -> (u16, String) {
    let (status, _, bytes) = send_raw(
        app,
        Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(body.to_string()))
            .unwrap(),
    )
    .await;
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

async fn page(app: &Router, uri: &str) -> (u16, String) {
    let (status, _, bytes) = send_raw(
        app,
        Request::builder().uri(uri).body(Body::empty()).unwrap(),
    )
    .await;
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn outside_guests_get_emails_and_answer_by_link(db: PgPool) {
    let smtp = fake_smtp::start().await;
    let (app, state) = test_app_with_state(db.clone(), &smtp.env());
    let (t, _ana) = pair(&app).await;
    let ev = event(
        &app,
        &t,
        json!({"title": "Dinner", "space": "family", "starts_at": "2027-01-12T18:00:00Z",
               "ends_at": "2027-01-12T20:00:00Z", "location": "Home",
               "meeting_url": "https://meet.jit.si/Homy-abc",
               "guests": [{"email": "ana@example.com"}, {"email": "zoe@outside.test", "name": "Zoé"}]}),
    )
    .await;
    let id = ev["id"].as_str().unwrap().to_string();
    drain(&state, 10).await;
    let sent = smtp.messages();
    // Members are invited in Homy; only the outside guest gets an email.
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].to, ["zoe@outside.test"]);
    assert!(sent[0].data.contains("method=REQUEST"), "{}", sent[0].data);
    assert!(sent[0].data.contains("Dinner"));

    // The answer page: a form, so opening the link answers nothing.
    let zoe = attendee_id(&db, &id, "zoe@outside.test").await;
    let token = homy_core::calendar::scheduling::token(state.storage.key(), zoe);
    let (status, html) = page(&app, &format!("/api/calendar/answer/{token}")).await;
    assert_eq!(status, 200);
    assert!(html.contains("Dinner") && html.contains("<form"), "{html}");
    let r = send(&app, "GET", &format!("/api/events/{id}"), Some(&t), None).await;
    assert_eq!(
        guest(&r.json, "zoe@outside.test")["partstat"],
        "needs-action"
    );

    let (status, html) = form(
        &app,
        &format!("/api/calendar/answer/{token}"),
        "answer=declined",
    )
    .await;
    assert_eq!(status, 200);
    assert!(html.contains("not going"), "{html}");
    let r = send(&app, "GET", &format!("/api/events/{id}"), Some(&t), None).await;
    assert_eq!(guest(&r.json, "zoe@outside.test")["partstat"], "declined");

    // A forged or a member's token answers nothing.
    let (status, _) = page(&app, &format!("/api/calendar/answer/{zoe}.forged")).await;
    assert_eq!(status, 404);
    let ana_row = attendee_id(&db, &id, "ana@example.com").await;
    let ana_token = homy_core::calendar::scheduling::token(state.storage.key(), ana_row);
    let (status, _) = form(
        &app,
        &format!("/api/calendar/answer/{ana_token}"),
        "answer=accepted",
    )
    .await;
    assert_eq!(status, 404);

    // A new time is an update: guests hear about it again, with a higher sequence.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/events/{id}"),
        Some(&t),
        Some(json!({"starts_at": "2027-01-12T19:00:00Z", "ends_at": "2027-01-12T21:00:00Z"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["sequence"], 1);
    // Notes alone don't email anyone.
    send(
        &app,
        "PATCH",
        &format!("/api/events/{id}"),
        Some(&t),
        Some(json!({"notes": "Bring dessert"})),
    )
    .await;
    drain(&state, 10).await;
    let sent = smtp.messages();
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert!(sent[1].data.contains("SEQUENCE:1") || sent[1].data.contains("method=REQUEST"));

    // Removing a guest who was emailed sends them a cancellation.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/events/{id}"),
        Some(&t),
        Some(json!({"guests": [{"email": "ana@example.com"}]})),
    )
    .await;
    assert_eq!(r.json["guests"].as_array().unwrap().len(), 1);
    drain(&state, 10).await;
    let sent = smtp.messages();
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert_eq!(sent[2].to, ["zoe@outside.test"]);
    assert!(sent[2].data.contains("method=CANCEL"), "{}", sent[2].data);

    // Deleting an event cancels it for its outside guests.
    let ev = event(
        &app,
        &t,
        json!({"title": "Lunch", "space": "mine", "starts_at": "2027-01-14T12:00:00Z",
               "guests": [{"email": "max@outside.test"}]}),
    )
    .await;
    drain(&state, 10).await;
    assert_eq!(smtp.messages().len(), 4);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/events/{}", ev["id"].as_str().unwrap()),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    drain(&state, 10).await;
    let sent = smtp.messages();
    assert_eq!(sent.len(), 5, "{sent:?}");
    assert_eq!(sent[4].to, ["max@outside.test"]);
    assert!(sent[4].data.contains("method=CANCEL"));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn without_smtp_guests_are_kept_and_nothing_is_sent(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let ev = event(
        &app,
        &t,
        json!({"title": "Call", "starts_at": "2027-01-12T09:00:00Z",
               "guests": [{"email": "zoe@outside.test"}]}),
    )
    .await;
    assert_eq!(ev["guests"].as_array().unwrap().len(), 1);
    // The job runs and finishes without a mail server.
    drain(&state, 10).await;
    let r = send(&app, "POST", "/api/events", Some(&t), Some(json!({
        "title": "Bad", "starts_at": "2027-01-12T09:00:00Z", "guests": [{"email": "not an email"}]
    })))
    .await;
    assert_eq!(r.status, 400);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn read_only_calendars_refuse_changes(db: PgPool) {
    let app = test_app(db.clone());
    let t = owner(&app).await;
    let ev = event(
        &app,
        &t,
        json!({"title": "Fixed", "starts_at": "2027-01-12T09:00:00Z"}),
    )
    .await;
    sqlx::query("UPDATE calendars SET read_only = true WHERE id = $1")
        .bind(ev["calendar_id"].as_str().unwrap().parse::<Uuid>().unwrap())
        .execute(&db)
        .await
        .unwrap();
    let id = ev["id"].as_str().unwrap();
    let r = send(
        &app,
        "PATCH",
        &format!("/api/events/{id}"),
        Some(&t),
        Some(json!({"title": "Changed"})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    let r = send(&app, "DELETE", &format!("/api/events/{id}"), Some(&t), None).await;
    assert_eq!(r.status, 400);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn meeting_links_follow_the_households_settings(db: PgPool) {
    let app = test_app(db);
    let (t, ana) = pair(&app).await;
    let r = send(&app, "GET", "/api/calendar/settings", Some(&ana), None).await;
    assert_eq!(r.json["meetings"]["jitsi"], true);
    assert_eq!(r.json["meetings"]["jitsi_url"], "https://meet.jit.si");

    let r = send(&app, "GET", "/api/calendar/meetings", Some(&ana), None).await;
    let opts = r.json.as_array().unwrap();
    let of = |p: &str| opts.iter().find(|o| o["provider"] == p).unwrap().clone();
    assert_eq!(of("jitsi")["ready"], true);
    // Google, Microsoft and Zoom aren't set up on this server.
    assert_eq!(of("google_meet")["needs"], "server");
    assert_eq!(of("teams")["needs"], "server");
    assert_eq!(of("zoom")["needs"], "server");

    let r = send(
        &app,
        "POST",
        "/api/calendar/meetings",
        Some(&ana),
        Some(json!({"provider": "jitsi", "title": "Sync"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert!(
        r.json["url"]
            .as_str()
            .unwrap()
            .starts_with("https://meet.jit.si/Homy-"),
        "{:?}",
        r.json
    );
    let r = send(
        &app,
        "POST",
        "/api/calendar/meetings",
        Some(&ana),
        Some(json!({"provider": "zoom"})),
    )
    .await;
    assert_eq!(r.status, 400);

    // Members can't change the settings; the owner can.
    let settings = json!({"meetings": {"jitsi": true, "jitsi_url": "https://jitsi.home.test/",
        "google_meet": false, "teams": false, "zoom": false}});
    let r = send(
        &app,
        "PUT",
        "/api/calendar/settings",
        Some(&ana),
        Some(settings.clone()),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "PUT",
        "/api/calendar/settings",
        Some(&t),
        Some(settings),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["meetings"]["jitsi_url"], "https://jitsi.home.test");
    let r = send(&app, "GET", "/api/calendar/meetings", Some(&ana), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 1);
    let r = send(
        &app,
        "POST",
        "/api/calendar/meetings",
        Some(&ana),
        Some(json!({"provider": "jitsi"})),
    )
    .await;
    assert!(
        r.json["url"]
            .as_str()
            .unwrap()
            .starts_with("https://jitsi.home.test/Homy-")
    );
    let r = send(
        &app,
        "PUT",
        "/api/calendar/settings",
        Some(&t),
        Some(json!({"meetings": {"jitsi": true, "jitsi_url": "ftp://x"}})),
    )
    .await;
    assert_eq!(r.status, 400);
}

async fn dav_put(app: &Router, path: &str, user: &str, pass: &str, body: &str) -> u16 {
    let (status, _, _) = send_raw(
        app,
        Request::builder()
            .method("PUT")
            .uri(path)
            .header(
                "authorization",
                format!("Basic {}", B64.encode(format!("{user}:{pass}"))),
            )
            .header("content-type", "text/calendar")
            .body(Body::from(body.to_string()))
            .unwrap(),
    )
    .await;
    status
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn devices_invite_over_caldav(db: PgPool) {
    let smtp = fake_smtp::start().await;
    let (app, state) = test_app_with_state(db, &smtp.env());
    let (t, ana) = pair(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/calendar/app-passwords",
        Some(&t),
        Some(json!({"name": "iPhone"})),
    )
    .await;
    let pass = r.json["secret"].as_str().unwrap().to_string();
    let r = send(&app, "GET", "/api/calendars", Some(&t), None).await;
    let cal = r.json.as_array().unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let path = format!("/dav/calendars/{cal}/standup.ics");
    let body = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Apple Inc.//iOS 18//EN\r\nBEGIN:VEVENT\r\n\
UID:standup-1\r\nDTSTAMP:20270101T100000Z\r\nDTSTART:20270110T080000Z\r\nDTEND:20270110T083000Z\r\n\
SUMMARY:Standup\r\nORGANIZER;CN=Owner:mailto:owner@example.com\r\n\
ATTENDEE;CN=Owner;PARTSTAT=ACCEPTED:mailto:owner@example.com\r\n\
ATTENDEE;CN=Ana;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:ana@example.com\r\n\
ATTENDEE;CN=Zoé;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:zoe@outside.test\r\n\
CONFERENCE;VALUE=URI;FEATURE=VIDEO:https://meet.jit.si/Homy-dav\r\n\
END:VEVENT\r\nEND:VCALENDAR\r\n";
    assert_eq!(
        dav_put(&app, &path, "owner@example.com", &pass, body).await,
        201
    );
    let r = send(&app, "GET", RANGE, Some(&t), None).await;
    let id = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["title"] == "Standup")
        .unwrap()["ref_id"]
        .as_str()
        .unwrap()
        .to_string();
    let r = send(&app, "GET", &format!("/api/events/{id}"), Some(&t), None).await;
    assert_eq!(r.json["organizer_email"], "owner@example.com");
    assert_eq!(r.json["meeting_url"], "https://meet.jit.si/Homy-dav");
    assert_eq!(
        r.json["guests"].as_array().unwrap().len(),
        2,
        "{:?}",
        r.json
    );
    let r = send(&app, "GET", "/api/calendar/invitations", Some(&ana), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 1);
    drain(&state, 10).await;
    let sent = smtp.messages();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].to, ["zoe@outside.test"]);

    // A copy of someone else's invitation is kept, but nobody is emailed.
    let path = format!("/dav/calendars/{cal}/party.ics");
    let body = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Apple Inc.//iOS 18//EN\r\nBEGIN:VEVENT\r\n\
UID:party-1\r\nDTSTAMP:20270101T100000Z\r\nDTSTART:20270111T180000Z\r\nDTEND:20270111T230000Z\r\n\
SUMMARY:Party\r\nORGANIZER:mailto:host@outside.test\r\n\
ATTENDEE;PARTSTAT=ACCEPTED:mailto:owner@example.com\r\n\
ATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:max@outside.test\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    assert_eq!(
        dav_put(&app, &path, "owner@example.com", &pass, body).await,
        201
    );
    drain(&state, 10).await;
    assert_eq!(smtp.messages().len(), 1);
}

async fn rpc(app: &Router, token: &str, name: &str, args: Value) -> Value {
    let r = send(
        app,
        "POST",
        "/mcp?tz=Europe/Zurich",
        Some(token),
        Some(json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": name, "arguments": args}
        })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["result"].clone()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_assistant_invites_and_adds_meeting_links(db: PgPool) {
    let app = test_app(db);
    let (t, ana) = pair(&app).await;
    let r = send(&app, "GET", "/api/calendars", Some(&t), None).await;
    let fam = family_space(&app, &t).await;
    let family = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["space_id"] == fam)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    send(
        &app,
        "PATCH",
        &format!("/api/calendars/{family}"),
        Some(&t),
        Some(json!({"agent_access": "write"})),
    )
    .await;
    let tok = send(
        &app,
        "POST",
        "/api/tokens",
        Some(&t),
        Some(json!({"name": "agent"})),
    )
    .await;
    let agent = tok.json["secret"].as_str().unwrap().to_string();
    let r = rpc(
        &app,
        &agent,
        "add_event",
        json!({"title": "Game night", "date": "2027-01-18", "start_time": "19:00",
               "invite": ["ana@example.com"], "meeting": true}),
    )
    .await;
    let text = r["content"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("ana@example.com") && text.contains("meet.jit.si"),
        "{text}"
    );
    let r = send(&app, "GET", "/api/calendar/invitations", Some(&ana), None).await;
    assert_eq!(r.json[0]["title"], "Game night");
    let id = r.json[0]["id"].as_str().unwrap().to_string();

    // Inviting more keeps the guests already there.
    let r = rpc(
        &app,
        &agent,
        "update_event",
        json!({"id": id, "invite": ["zoe@outside.test"]}),
    )
    .await;
    let text = r["content"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("ana@example.com") && text.contains("zoe@outside.test"),
        "{text}"
    );
}

async fn serve(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{addr}")
}

/// Sign `t`'s member in to `provider` through the mock; returns where the browser lands.
async fn sign_in(app: &Router, t: &str, provider: &str) -> String {
    let r = send(
        app,
        "POST",
        &format!("/api/calendar/oauth/{provider}/start"),
        Some(t),
        Some(json!({"server_url": "https://homy.example.org",
                    "return_to": "https://homy.example.org/calendar"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let url = r.json["url"].as_str().unwrap();
    let state = url
        .split(['?', '&'])
        .find_map(|p| p.strip_prefix("state="))
        .unwrap()
        .to_string();
    use tower::ServiceExt;
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/calendar/oauth/callback?state={state}&code=ok"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 303);
    resp.headers()["location"].to_str().unwrap().to_string()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn zoom_and_google_meet_links_use_the_members_accounts(db: PgPool) {
    use axum::{
        http::HeaderMap,
        routing::{get, post},
    };
    let zoom_basic = format!("Basic {}", B64.encode("z-client:z-secret"));
    let mock = serve(
        Router::new()
            .route(
                "/zoom/token",
                post(move |h: HeaderMap, body: String| async move {
                    // Zoom wants the app's keys in a Basic header.
                    assert_eq!(h["authorization"].to_str().unwrap(), zoom_basic);
                    assert!(body.contains("code=ok"), "{body}");
                    axum::Json(
                        json!({"access_token": "zoom-at", "refresh_token": "zoom-rt",
                                      "expires_in": 3600, "token_type": "bearer"}),
                    )
                }),
            )
            .route(
                "/zoom/api/users/me",
                get(|| async { axum::Json(json!({"email": "owner@zoom.test"})) }),
            )
            .route(
                "/zoom/api/users/me/meetings",
                post(
                    |h: HeaderMap, axum::Json(b): axum::Json<Value>| async move {
                        assert_eq!(h["authorization"], "Bearer zoom-at");
                        assert_eq!(b["topic"], "Review");
                        axum::Json(json!({"join_url": "https://zoom.us/j/123"}))
                    },
                ),
            )
            .route(
                "/google/token",
                post(|| async {
                    axum::Json(json!({"access_token": "g-at", "refresh_token": "g-rt",
                                      "expires_in": 3600, "token_type": "Bearer"}))
                }),
            )
            .route(
                "/google/userinfo",
                get(|| async { axum::Json(json!({"email": "owner@gmail.test"})) }),
            )
            .route(
                "/google/meet",
                post(|h: HeaderMap| async move {
                    assert_eq!(h["authorization"], "Bearer g-at");
                    axum::Json(json!({"meetingUri": "https://meet.google.com/abc-defg-hij"}))
                }),
            ),
    )
    .await;
    let env = [
        ("HOMY_ZOOM_CLIENT_ID", "z-client".to_string()),
        ("HOMY_ZOOM_CLIENT_SECRET", "z-secret".to_string()),
        ("HOMY_ZOOM_AUTH_URL", format!("{mock}/zoom/auth")),
        ("HOMY_ZOOM_TOKEN_URL", format!("{mock}/zoom/token")),
        ("HOMY_ZOOM_API_URL", format!("{mock}/zoom/api")),
        ("HOMY_GOOGLE_CLIENT_ID", "g-client".to_string()),
        ("HOMY_GOOGLE_CLIENT_SECRET", "g-secret".to_string()),
        ("HOMY_GOOGLE_AUTH_URL", format!("{mock}/google/auth")),
        ("HOMY_GOOGLE_TOKEN_URL", format!("{mock}/google/token")),
        (
            "HOMY_GOOGLE_USERINFO_URL",
            format!("{mock}/google/userinfo"),
        ),
        ("HOMY_GOOGLE_MEET_URL", format!("{mock}/google/meet")),
    ];
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let (app, _) = test_app_with_state(db, &env);
    let t = owner(&app).await;
    let r = send(&app, "GET", "/api/calendar/meetings", Some(&t), None).await;
    let needs = |r: &Value, p: &str| {
        r.as_array()
            .unwrap()
            .iter()
            .find(|o| o["provider"] == p)
            .unwrap()["needs"]
            .clone()
    };
    assert_eq!(needs(&r.json, "zoom"), "account");
    assert_eq!(needs(&r.json, "google_meet"), "account");
    let r = send(
        &app,
        "POST",
        "/api/calendar/meetings",
        Some(&t),
        Some(json!({"provider": "zoom", "title": "Review"})),
    )
    .await;
    assert_eq!(r.status, 400);

    // Zoom sign-in lands back without opening the calendar picker.
    let to = sign_in(&app, &t, "zoom").await;
    assert!(to.contains("meetingAccount="), "{to}");
    let to = sign_in(&app, &t, "google").await;
    assert!(to.contains("calendarAccount="), "{to}");
    let r = send(&app, "GET", "/api/calendar/meetings", Some(&t), None).await;
    assert!(
        r.json
            .as_array()
            .unwrap()
            .iter()
            .filter(|o| o["provider"] != "teams")
            .all(|o| o["ready"] == true),
        "{:?}",
        r.json
    );

    let r = send(
        &app,
        "POST",
        "/api/calendar/meetings",
        Some(&t),
        Some(json!({"provider": "zoom", "title": "Review", "starts_at": "2027-01-12T09:00:00Z"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["url"], "https://zoom.us/j/123");
    let r = send(
        &app,
        "POST",
        "/api/calendar/meetings",
        Some(&t),
        Some(json!({"provider": "google_meet", "title": "Review"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["url"], "https://meet.google.com/abc-defg-hij");
}
