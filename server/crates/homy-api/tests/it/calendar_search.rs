//! Finding events by their words (`GET /api/events/search`).
use crate::common;
use axum::Router;
use chrono::{Duration, SecondsFormat, Utc};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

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

/// A day and hour from now, as the API reads it.
fn at(days: i64, hours: i64) -> String {
    (Utc::now() + Duration::days(days) + Duration::hours(hours))
        .to_rfc3339_opts(SecondsFormat::Secs, true)
}

async fn event(app: &Router, t: &str, days: i64, body: Value) -> Value {
    let mut full = json!({"starts_at": at(days, 0), "ends_at": at(days, 1)});
    full.as_object_mut()
        .unwrap()
        .extend(body.as_object().unwrap().clone());
    let r = send(app, "POST", "/api/events", Some(t), Some(full)).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json
}

async fn find(app: &Router, t: &str, q: &str) -> Vec<Value> {
    let r = send(
        app,
        "GET",
        &format!("/api/events/search?tz=Europe/Zurich&q={q}"),
        Some(t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json.as_array().unwrap().clone()
}

fn titles(found: &[Value]) -> Vec<&str> {
    found.iter().map(|o| o["title"].as_str().unwrap()).collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn finds_words_whatever_their_accents_next_events_first(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    event(&app, &t, -300, json!({"title": "Fête de Léa"})).await;
    event(&app, &t, -10, json!({"title": "Fête du village"})).await;
    event(&app, &t, 40, json!({"title": "Fête de Noël"})).await;
    event(
        &app,
        &t,
        5,
        json!({"title": "Dentist", "location": "Salle des fêtes"}),
    )
    .await;

    let found = find(&app, &t, "fete").await;
    assert_eq!(
        titles(&found),
        ["Dentist", "Fête de Noël", "Fête du village", "Fête de Léa"]
    );
    // Every word, in any order, from the title or the place.
    assert_eq!(
        titles(&find(&app, &t, "LEA%20f%C3%AAte").await),
        ["Fête de Léa"]
    );
    assert_eq!(
        titles(&find(&app, &t, "salle%20dentist").await),
        ["Dentist"]
    );
    assert!(find(&app, &t, "fete%20nothing").await.is_empty());
    assert!(find(&app, &t, "%20").await.is_empty());
    // A percent sign is a character like another.
    assert!(find(&app, &t, "%25").await.is_empty());
    let r = send(
        &app,
        "GET",
        "/api/events/search?q=fete&limit=1",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(titles(r.json.as_array().unwrap()), ["Dentist"]);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_repeating_event_comes_once_at_its_next_or_last_time(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let yoga = event(
        &app,
        &t,
        -30,
        json!({"title": "Yoga", "rrule": "FREQ=WEEKLY"}),
    )
    .await;
    event(
        &app,
        &t,
        -60,
        json!({"title": "Yoga trial", "rrule": "FREQ=WEEKLY;COUNT=3"}),
    )
    .await;
    let found = find(&app, &t, "yoga").await;
    assert_eq!(titles(&found), ["Yoga", "Yoga trial"]);
    assert_eq!(found[0]["ref_id"], yoga["id"]);
    assert_eq!(found[0]["recurring"], true);
    let next = found[0]["starts_at"].as_str().unwrap();
    assert!(
        next > at(0, 0).as_str() && next <= at(7, 0).as_str(),
        "{next}"
    );
    let last = found[1]["starts_at"].as_str().unwrap();
    assert!(
        last > at(-47, 0).as_str() && last < at(-45, 0).as_str(),
        "{last}"
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn finds_only_what_the_calendar_shows_the_member(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let (t, ana) = pair(&app).await;
    event(
        &app,
        &t,
        1,
        json!({"title": "Trip secret", "space": "mine"}),
    )
    .await;
    event(
        &app,
        &t,
        2,
        json!({"title": "Trip together", "space": "family"}),
    )
    .await;
    event(
        &app,
        &t,
        3,
        json!({"title": "Trip planning", "space": "mine",
               "guests": [{"email": "ana@example.com"}]}),
    )
    .await;

    let found = find(&app, &ana, "trip").await;
    assert_eq!(titles(&found), ["Trip together", "Trip planning"]);
    assert_eq!(found[1]["invited"], true);
    assert_eq!(find(&app, &t, "trip").await.len(), 3);

    // A calendar the member hid.
    let cals = send(&app, "GET", "/api/calendars", Some(&ana), None).await;
    let family = cals.json[0]["id"].as_str().unwrap();
    let r = send(
        &app,
        "PATCH",
        &format!("/api/calendars/{family}"),
        Some(&ana),
        Some(json!({"hidden": true})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(titles(&find(&app, &ana, "trip").await), ["Trip planning"]);

    // Another household.
    let other = register(&app, "zoe@example.com", None).await;
    let other = other.json["token"].as_str().unwrap();
    assert!(find(&app, other, "trip").await.is_empty());
    let r = send(&app, "GET", "/api/events/search?q=trip", None, None).await;
    assert_eq!(r.status, 401);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn follows_the_selected_spaces_and_the_app(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    event(&app, &t, 1, json!({"title": "Trip alone", "space": "mine"})).await;
    event(
        &app,
        &t,
        2,
        json!({"title": "Trip together", "space": "family"}),
    )
    .await;
    let spaces = send(&app, "GET", "/api/spaces", Some(&t), None).await.json;
    let family = spaces
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["kind"] == "family")
        .unwrap();
    let r = send(
        &app,
        "PUT",
        "/api/spaces/view",
        Some(&t),
        Some(json!({"selected": [family["id"]]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(titles(&find(&app, &t, "trip").await), ["Trip together"]);

    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&t),
        Some(json!({"enabled": ["contacts"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(&app, "GET", "/api/events/search?q=trip", Some(&t), None).await;
    assert_eq!(r.status, 404);
}

/// The other apps' searches ignore accents too, both ways round.
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn every_app_finds_names_whatever_their_accents(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let post = async |path: &str, body: Value| {
        let r = send(&app, "POST", path, Some(&t), Some(body)).await;
        assert!(r.status < 300, "{path} {:?}", r.json);
        r.json
    };
    post("/api/contacts", json!({"name": "Hôtel Bellevue"})).await;
    post(
        "/api/invoices",
        json!({"payee": "Hôtel Bellevue", "amount_minor": 100, "due_date": "2030-01-01"}),
    )
    .await;
    let account = post("/api/accounts", json!({"name": "Everyday"})).await;
    post(
        "/api/transactions",
        json!({"account_id": account["id"], "booked_on": "2026-01-01", "amount_minor": -100,
               "payee": "Hôtel Bellevue"}),
    )
    .await;
    // Far from the name as typed, so that only the letters can match, not the resemblance.
    for q in ["hotel%20b", "H%C3%94TEL", "hot", "h%C3%B4t"] {
        for (path, list) in [
            ("/api/contacts?", ""),
            ("/api/invoices?status=all&", "items"),
            ("/api/transactions?", "items"),
            ("/api/merchants?", ""),
        ] {
            let r = send(&app, "GET", &format!("{path}q={q}"), Some(&t), None).await;
            let found = if list.is_empty() {
                &r.json
            } else {
                &r.json[list]
            };
            assert_eq!(
                found.as_array().map(Vec::len),
                Some(1),
                "{path}{q} {:?}",
                r.json
            );
        }
    }
}
