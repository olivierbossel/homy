use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

pub async fn import(app: &Router, token: &str, ics: &str) -> (u16, Value) {
    let b = "homyboundary";
    let body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"tz\"\r\n\r\nEurope/Zurich\r\n\
--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"school.ics\"\r\nContent-Type: text/calendar\r\n\r\n{ics}\r\n--{b}--\r\n"
    );
    let req = Request::post("/api/events/import")
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn events<'a>(r: &'a Value, kind: &str) -> Vec<&'a Value> {
    r.as_array()
        .unwrap()
        .iter()
        .filter(|o| o["kind"] == kind)
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn recurrence_across_dst_and_skip(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    // Fridays 17:00 Zurich (CEST, UTC+2) from 2026-10-16; DST ends on 2026-10-25.
    let r = send(&app, "POST", "/api/events", Some(&t), Some(json!({
        "title": "Natation", "starts_at": "2026-10-16T15:00:00Z", "ends_at": "2026-10-16T16:00:00Z",
        "tz": "Europe/Zurich", "rrule": "RRULE:FREQ=WEEKLY;BYDAY=FR"
    }))).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let id = r.json["id"].as_str().unwrap().to_string();
    assert_eq!(r.json["rrule"], "FREQ=WEEKLY;BYDAY=FR");

    let range = "/api/events?from=2026-10-19&to=2026-11-01&tz=Europe/Zurich";
    let r = send(&app, "GET", range, Some(&t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let ev = events(&r.json, "event");
    let starts: Vec<_> = ev
        .iter()
        .map(|o| o["starts_at"].as_str().unwrap())
        .collect();
    // Both at 17:00 local: 15:00Z in summer time, 16:00Z after the change.
    assert_eq!(starts, ["2026-10-23T15:00:00Z", "2026-10-30T16:00:00Z"]);
    assert_eq!(ev[0]["date"], "2026-10-23");
    assert_eq!(ev[0]["recurring"], true);

    let r = send(
        &app,
        "POST",
        &format!("/api/events/{id}/skip"),
        Some(&t),
        Some(json!({"starts_at": "2026-10-23T15:00:00Z"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(&app, "GET", range, Some(&t), None).await;
    let ev = events(&r.json, "event");
    assert_eq!(ev.len(), 1);
    assert_eq!(ev[0]["date"], "2026-10-30");

    // A one-off all-day event keeps its local day.
    let r = send(&app, "POST", "/api/events", Some(&t), Some(json!({
        "title": "Noël", "starts_at": "2026-12-24T23:00:00Z", "all_day": true, "tz": "Europe/Zurich"
    }))).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let r = send(
        &app,
        "GET",
        "/api/events?from=2026-12-25&to=2026-12-25&tz=America/New_York",
        Some(&t),
        None,
    )
    .await;
    // 2026-12-25 is also a Friday (Natation), so pick Noël by title.
    let ev: Vec<_> = events(&r.json, "event")
        .into_iter()
        .filter(|o| o["title"] == "Noël")
        .collect();
    assert_eq!(ev.len(), 1);
    assert_eq!(
        (ev[0]["date"].as_str(), ev[0]["end_date"].as_str()),
        (Some("2026-12-25"), Some("2026-12-25"))
    );

    let r = send(
        &app,
        "GET",
        "/api/events?from=2026-12-24&to=2026-12-24&tz=America/New_York",
        Some(&t),
        None,
    )
    .await;
    assert!(
        events(&r.json, "event")
            .iter()
            .all(|o| o["title"] != "Noël")
    );

    // Validation.
    let r = send(
        &app,
        "POST",
        "/api/events",
        Some(&t),
        Some(json!({
            "title": "x", "starts_at": "2026-10-16T15:00:00Z", "rrule": "FREQ=SOMETIMES"
        })),
    )
    .await;
    assert_eq!(r.status, 400);
    let r = send(
        &app,
        "POST",
        "/api/events",
        Some(&t),
        Some(json!({
            "title": "x", "starts_at": "2026-10-16T15:00:00Z", "tz": "Mars/Olympus"
        })),
    )
    .await;
    assert_eq!(r.status, 400);

    // Clearing the rule makes it a one-off.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/events/{id}"),
        Some(&t),
        Some(json!({"rrule": null})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert!(r.json["rrule"].is_null());
    assert_eq!(r.json["exdates"], json!([]));
    let r = send(&app, "DELETE", &format!("/api/events/{id}"), Some(&t), None).await;
    assert_eq!(r.status, 204);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn money_dates_on_calendar(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/invoices",
        Some(&t),
        Some(json!({
            "payee": "Swisscom", "amount_minor": 8990, "due_date": "2026-12-31", "space": "family"
        })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let inv = r.json["id"].clone();
    let family = r.json["space_id"].clone();
    let r = send(&app, "POST", "/api/subscriptions", Some(&t), Some(json!({
        "name": "Mobilière", "amount_minor": 120000, "interval": "year", "anchor_date": "2026-01-15",
        "notice_days": 90
    }))).await;
    assert_eq!(r.status, 201, "{:?}", r.json);

    let r = send(
        &app,
        "GET",
        "/api/events?from=2026-12-01&to=2027-01-31&tz=Europe/Zurich",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let bill = events(&r.json, "invoice");
    assert_eq!(bill.len(), 1);
    assert_eq!(bill[0]["ref_id"], inv);
    assert_eq!(bill[0]["date"], "2026-12-31");
    assert_eq!(bill[0]["amount_minor"], 8990);
    let renewals = events(&r.json, "renewal");
    assert_eq!(renewals.len(), 1);
    // Each says its space, so that the app marks those of others.
    assert_eq!(bill[0]["space_id"], family);
    assert!(renewals[0]["space_id"].is_string() && renewals[0]["space_id"] != family);
    assert_eq!(renewals[0]["date"], "2027-01-15");
    // 2027-01-15 − 90 days falls in October, outside the range.
    assert!(events(&r.json, "cancel_by").is_empty());
    let r = send(
        &app,
        "GET",
        "/api/events?from=2026-10-01&to=2026-10-31&tz=Europe/Zurich",
        Some(&t),
        None,
    )
    .await;
    let c = events(&r.json, "cancel_by");
    assert_eq!(c.len(), 1);
    assert_eq!(c[0]["date"], "2026-10-17");
}

const ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:camp-2027@ecole\r\n\
DTSTART;VALUE=DATE:20270208\r\nDTEND;VALUE=DATE:20270213\r\nSUMMARY:Camp de ski\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:chorale@ecole\r\nDTSTART:20270106T183000\r\nDTEND:20270106T200000\r\n\
RRULE:FREQ=WEEKLY;UNTIL=20270630\r\nSUMMARY:Chorale\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn ics_import_and_feed(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let (status, r) = import(&app, &t, ICS).await;
    assert_eq!(status, 200, "{r:?}");
    assert_eq!(r, json!({"created": 2, "updated": 0}));
    let (_, r) = import(
        &app,
        &t,
        &ICS.replace("Camp de ski", "Camp de ski (Leysin)"),
    )
    .await;
    assert_eq!(r, json!({"created": 0, "updated": 2}));

    let r = send(
        &app,
        "GET",
        "/api/events?from=2027-01-01&to=2027-02-28&tz=Europe/Zurich",
        Some(&t),
        None,
    )
    .await;
    let ev = events(&r.json, "event");
    let camp: Vec<_> = ev
        .iter()
        .filter(|o| o["title"] == "Camp de ski (Leysin)")
        .collect();
    assert_eq!(camp.len(), 1);
    assert_eq!(
        (camp[0]["date"].as_str(), camp[0]["end_date"].as_str()),
        (Some("2027-02-08"), Some("2027-02-12"))
    );
    let choir: Vec<_> = ev.iter().filter(|o| o["title"] == "Chorale").collect();
    // Floating 18:30 read in Europe/Zurich: Wednesdays in January and February.
    assert_eq!(choir.len(), 8);
    assert_eq!(choir[0]["starts_at"], "2027-01-06T17:30:00Z");

    let (status, _) = import(&app, &t, "not a calendar").await;
    assert_eq!(status, 400);

    // Feed.
    let r = send(&app, "GET", "/api/calendar/feed", Some(&t), None).await;
    assert_eq!(r.json["active"], false);
    let r = send(&app, "POST", "/api/calendar/feed", Some(&t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let token = r.json["token"].as_str().unwrap().to_string();
    let get_feed = |tok: String| {
        let app = app.clone();
        async move {
            let req = Request::get(format!("/api/calendar/feed.ics?token={tok}"))
                .body(Body::empty())
                .unwrap();
            send_raw(&app, req).await
        }
    };
    let (status, ct, body) = get_feed(token.clone()).await;
    assert_eq!(status, 200);
    assert!(ct.starts_with("text/calendar"));
    let body = String::from_utf8(body).unwrap();
    assert!(body.contains("UID:chorale@ecole"));
    assert!(body.contains("SUMMARY:Camp de ski (Leysin)"));

    send(&app, "POST", "/api/calendar/feed", Some(&t), None).await;
    let (status, _, _) = get_feed(token).await;
    assert_eq!(status, 404);
    let r = send(&app, "DELETE", "/api/calendar/feed", Some(&t), None).await;
    assert_eq!(r.status, 204);
    assert_eq!(
        send(&app, "GET", "/api/calendar/feed", Some(&t), None)
            .await
            .json["active"],
        false
    );

    // Household scope.
    let r = send(
        &app,
        "GET",
        "/api/events?from=2027-01-01&to=2027-02-28",
        None,
        None,
    )
    .await;
    assert_eq!(r.status, 401);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn occurrences_carry_the_meeting_link_and_a_series_moves_whole(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/calendars",
        Some(&t),
        Some(json!({"name": "Work", "color": "amber", "space": "mine"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let work = r.json["id"].clone();
    let r = send(&app, "POST", "/api/events", Some(&t), Some(json!({
        "title": "Review", "starts_at": "2026-10-16T15:00:00Z", "ends_at": "2026-10-16T16:00:00Z",
        "tz": "Europe/Zurich", "rrule": "FREQ=WEEKLY", "meeting_url": "https://meet.example/x"
    }))).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let id = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        &format!("/api/events/{id}/skip"),
        Some(&t),
        Some(json!({"starts_at": "2026-10-23T15:00:00Z"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);

    let r = send(
        &app,
        "PATCH",
        &format!("/api/events/{id}"),
        Some(&t),
        Some(json!({"calendar_id": work})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let range = "/api/events?from=2026-10-12&to=2026-11-01&tz=Europe/Zurich";
    let r = send(&app, "GET", range, Some(&t), None).await;
    let ev = events(&r.json, "event");
    // The occurrence that was skipped stays skipped.
    assert_eq!(ev.len(), 2, "{ev:?}");
    for o in ev {
        assert_eq!(o["calendar_id"], work);
        assert_eq!(o["meeting_url"], "https://meet.example/x");
        assert_eq!(o["detached"], false);
    }
}
