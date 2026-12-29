use crate::common;
use crate::guests::join;
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn ok(app: &Router, method: &str, uri: &str, token: &str, body: Option<Value>) -> Value {
    let r = send(app, method, uri, Some(token), body).await;
    assert!(r.status < 300, "{method} {uri}: {} {:?}", r.status, r.json);
    r.json
}

async fn calendar(app: &Router, token: &str, name: &str, space: &str) -> String {
    let body = json!({"name": name, "space": space});
    let c = ok(app, "POST", "/api/calendars", token, Some(body)).await;
    c["id"].as_str().unwrap().to_string()
}

async fn event(app: &Router, token: &str, cal: &str, title: &str, more: Value) -> String {
    let mut body = json!({"title": title, "calendar_id": cal, "tz": "Europe/Zurich",
        "starts_at": "2026-12-09T09:00:00Z", "ends_at": "2026-12-09T10:00:00Z"});
    for (k, v) in more.as_object().unwrap() {
        body[k] = v.clone();
    }
    let e = ok(app, "POST", "/api/events", token, Some(body)).await;
    e["id"].as_str().unwrap().to_string()
}

async fn share(app: &Router, token: &str, body: Value) -> (u16, Value) {
    let r = send(app, "POST", "/api/calendar-shares", Some(token), Some(body)).await;
    (r.status, r.json)
}

/// A visitor's request: no account.
async fn visit(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (u16, Value) {
    let r = send(app, method, uri, None, body).await;
    (r.status, r.json)
}

async fn ics(app: &Router, uri: &str) -> (u16, String) {
    let req = axum::http::Request::get(uri)
        .body(axum::body::Body::empty())
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    (status, String::from_utf8(bytes).unwrap())
}

const DECEMBER: &str = "from=2026-12-01&to=2026-12-31&tz=Europe/Zurich";

fn titles(list: &Value) -> Vec<&str> {
    let list = list.as_array().unwrap().iter();
    list.map(|o| o["title"].as_str().unwrap()).collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_link_shows_its_calendars_and_nothing_else(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let school = calendar(&app, &mom, "School", "family").await;
    let club = calendar(&app, &mom, "Club", "mine").await;
    let private = calendar(&app, &mom, "Private", "mine").await;
    let play = event(
        &app,
        &mom,
        &school,
        "Play",
        json!({"notes": "bring the costume", "location": "Hall",
               "meeting_url": "https://meet.example.com/secret",
               "guests": [{"email": "tom@example.com", "name": "Tom"}]}),
    )
    .await;
    event(
        &app,
        &mom,
        &club,
        "Match",
        json!({"rrule": "FREQ=WEEKLY", "starts_at": "2026-12-10T18:00:00Z",
               "ends_at": "2026-12-10T19:00:00Z"}),
    )
    .await;
    let doctor = event(&app, &mom, &private, "Doctor", json!({})).await;
    // The creator's own view doesn't matter: a hidden calendar shows all the same.
    let uri = format!("/api/calendars/{club}");
    ok(&app, "PATCH", &uri, &mom, Some(json!({"hidden": true}))).await;

    let (s, _) = share(&app, &mom, json!({"calendar_ids": []})).await;
    assert_eq!(s, 400);
    let unknown = "00000000-0000-0000-0000-000000000001";
    let (s, _) = share(&app, &mom, json!({"calendar_ids": [school, unknown]})).await;
    assert_eq!(s, 404);

    let (s, link) = share(&app, &mom, json!({"calendar_ids": [school, club]})).await;
    assert_eq!(s, 201, "{link:?}");
    assert_eq!(link["name"], "School, Club");
    assert_eq!(link["allow_edit"], false);
    let base = format!("/api/k/{}", link["token"].as_str().unwrap());
    let (s, info) = visit(&app, "GET", &base, None).await;
    assert_eq!(s, 200, "{info:?}");
    assert_eq!(info["calendars"][0]["name"], "School");
    assert_eq!(info["name"], "School, Club");
    assert_eq!(info["calendars"][1]["can_edit"], false);
    let events = format!("{base}/events?{DECEMBER}");
    let (s, list) = visit(&app, "GET", &events, None).await;
    assert_eq!(s, 200, "{list:?}");
    assert_eq!(titles(&list), ["Play", "Match", "Match", "Match", "Match"]);
    assert_eq!(list[0]["location"], "Hall");
    // What the household keeps for itself.
    assert_eq!(list[0]["meeting_url"], Value::Null);
    assert_eq!(list[0]["space_id"], Value::Null);
    let (s, one) = visit(&app, "GET", &format!("{base}/events/{play}"), None).await;
    assert_eq!((s, &one["notes"]), (200, &json!("")));
    for key in ["guests", "organizer_email", "reminders", "space_id"] {
        assert!(one.get(key).is_none(), "{key}");
    }
    let (s, text) = ics(&app, &format!("{base}/calendar.ics")).await;
    assert_eq!(s, 200);
    assert!(text.contains("SUMMARY:Play") && text.contains("SUMMARY:Match"));
    for hidden in [
        "costume",
        "secret",
        "tom@example.com",
        "Doctor",
        "ORGANIZER",
    ] {
        assert!(!text.contains(hidden), "{hidden}: {text}");
    }
    // Nothing of another calendar, even by its id.
    let (s, _) = visit(&app, "GET", &format!("{base}/events/{doctor}"), None).await;
    assert_eq!(s, 404);

    // Off by default: nothing can change.
    let new = json!({"title": "Zed", "starts_at": "2026-12-20T09:00:00Z"});
    let add = format!("{base}/events");
    assert_eq!(visit(&app, "POST", &add, Some(new.clone())).await.0, 403);
    let one = format!("{base}/events/{play}");
    assert_eq!(visit(&app, "PATCH", &one, Some(new.clone())).await.0, 403);
    assert_eq!(visit(&app, "DELETE", &one, None).await.0, 403);
    let at = json!({"starts_at": "2026-12-09T09:00:00Z"});
    let skip = format!("{one}/skip");
    assert_eq!(visit(&app, "POST", &skip, Some(at)).await.0, 403);

    // It follows its calendars, and ends with the last one.
    for id in [&club, &school] {
        ok(&app, "DELETE", &format!("/api/calendars/{id}"), &mom, None).await;
    }
    assert_eq!(visit(&app, "GET", &base, None).await.0, 404);
    let mine = ok(&app, "GET", "/api/calendar-shares", &mom, None).await;
    assert_eq!(mine[0]["status"], "gone");
    assert_eq!(mine[0]["views"], 1);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn visitors_change_events_where_a_link_lets_them(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    let school = calendar(&app, &mom, "School", "family").await;
    let private = calendar(&app, &mom, "Private", "mine").await;
    let doctor = event(&app, &mom, &private, "Doctor", json!({})).await;
    let play = event(
        &app,
        &mom,
        &school,
        "Play",
        json!({"notes": "bring the costume", "reminders": [30],
               "meeting_url": "https://meet.example.com/secret",
               "guests": [{"email": "tom@example.com", "name": "Tom"}]}),
    )
    .await;
    let body = json!({"calendar_ids": [school], "allow_edit": true});
    let (s, link) = share(&app, &mom, body).await;
    assert_eq!((s, &link["allow_edit"]), (201, &json!(true)));
    let base = format!("/api/k/{}", link["token"].as_str().unwrap());
    let add = format!("{base}/events");

    // Change: what the visitor doesn't see is kept, and they can't set it.
    let one = format!("{base}/events/{play}");
    let body = json!({"title": "School play", "location": "Hall", "notes": "hacked",
        "meeting_url": "https://evil.example.com", "guests": [], "reminders": []});
    let (s, shown) = visit(&app, "PATCH", &one, Some(body)).await;
    assert_eq!(s, 200, "{shown:?}");
    assert_eq!(shown["title"], "School play");
    assert_eq!(shown["notes"], "");
    let real = ok(&app, "GET", &format!("/api/events/{play}"), &mom, None).await;
    assert_eq!(real["title"], "School play");
    assert_eq!(real["location"], "Hall");
    assert_eq!(real["notes"], "bring the costume");
    assert_eq!(real["meeting_url"], "https://meet.example.com/secret");
    assert_eq!(real["reminders"], json!([30]));
    assert_eq!(real["guests"][0]["email"], "tom@example.com");

    // Add, to a calendar of the link only, with rules and dates that make sense.
    let new = |more: Value| {
        let mut b = json!({"title": "Rehearsal", "starts_at": "2026-12-10T18:00:00Z",
            "ends_at": "2026-12-10T19:00:00Z", "rrule": "FREQ=WEEKLY", "tz": "Europe/Zurich"});
        for (k, v) in more.as_object().unwrap() {
            b[k] = v.clone();
        }
        Some(b)
    };
    let (s, made) = visit(&app, "POST", &add, new(json!({}))).await;
    assert_eq!(s, 201, "{made:?}");
    assert_eq!(made["calendar_id"], json!(school));
    for (more, want) in [
        (json!({"calendar_id": private}), 404),
        (json!({"rrule": "FREQ=SECONDLY"}), 400),
        (json!({"starts_at": "0900-12-10T18:00:00Z"}), 400),
        (json!({"title": " "}), 400),
        (json!({"location": "x".repeat(501)}), 400),
    ] {
        let r = visit(&app, "POST", &add, new(more.clone())).await;
        assert_eq!(r.0, want, "{more}");
    }

    // One occurrence, then all of them.
    let weekly = format!("{add}/{}", made["id"].as_str().unwrap());
    let skip = format!("{weekly}/skip");
    let wrong = json!({"starts_at": "2026-12-11T18:00:00Z"});
    assert_eq!(visit(&app, "POST", &skip, Some(wrong)).await.0, 404);
    let second = json!({"starts_at": "2026-12-17T18:00:00Z"});
    assert_eq!(visit(&app, "POST", &skip, Some(second)).await.0, 200);
    let list = format!("{add}?{DECEMBER}");
    let (_, shown) = visit(&app, "GET", &list, None).await;
    let rehearsals = titles(&shown).iter().filter(|t| **t == "Rehearsal").count();
    assert_eq!(rehearsals, 3);
    assert_eq!(visit(&app, "DELETE", &weekly, None).await.0, 204);
    assert_eq!(visit(&app, "DELETE", &weekly, None).await.0, 404);

    // Nothing of another calendar, even by its id.
    let out = format!("{add}/{doctor}");
    let zed = json!({"title": "Zed"});
    assert_eq!(visit(&app, "PATCH", &out, Some(zed.clone())).await.0, 404);
    assert_eq!(visit(&app, "DELETE", &out, None).await.0, 404);

    // A read-only calendar stays so, and can't be the only one of such a link.
    sqlx::query("UPDATE calendars SET read_only = true WHERE id = $1::uuid")
        .bind(&school)
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(visit(&app, "PATCH", &one, Some(zed.clone())).await.0, 403);
    let (_, info) = visit(&app, "GET", &base, None).await;
    assert_eq!(info["calendars"][0]["can_edit"], false);
    let body = json!({"calendar_ids": [school], "allow_edit": true});
    assert_eq!(share(&app, &mom, body).await.0, 400);
    sqlx::query("UPDATE calendars SET read_only = false")
        .execute(&db)
        .await
        .unwrap();

    // A stopped link changes nothing any more.
    let uri = format!("/api/calendar-shares/{}", link["id"].as_str().unwrap());
    ok(&app, "DELETE", &uri, &mom, None).await;
    assert_eq!(visit(&app, "PATCH", &one, Some(zed)).await.0, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn passwords_people_and_apps(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    let (ana, ana_id) = join(&app, &mom, "ana@example.com", json!({"role": "member"})).await;
    let child = json!({"role": "member", "profile": "child"});
    let (leo, _) = join(&app, &mom, "leo@example.com", child).await;
    let guest = json!({"role": "member", "profile": "guest"});
    let (gus, _) = join(&app, &mom, "gus@example.com", guest).await;
    let people = json!({"name": "Parents", "members": [{"user_id": ana_id, "role": "edit"}]});
    let space = ok(&app, "POST", "/api/spaces", &mom, Some(people)).await;
    let school = calendar(&app, &mom, "School", space["id"].as_str().unwrap()).await;
    let family = calendar(&app, &mom, "Trips", "family").await;
    event(&app, &mom, &school, "Play", json!({"notes": "Room 12"})).await;

    // Nobody shares a calendar they can't see, and guests share none.
    let r = share(&app, &leo, json!({"calendar_ids": [school]})).await;
    assert_eq!(r.0, 404);
    let r = share(&app, &gus, json!({"calendar_ids": [family]})).await;
    assert!(r.0 == 403 || r.0 == 404, "{r:?}");

    let (s, link) = share(
        &app,
        &ana,
        json!({"calendar_ids": [school], "allow_edit": true, "include_notes": true,
               "allow_download": false, "password": "cake4all"}),
    )
    .await;
    assert_eq!(s, 201, "{link:?}");
    let base = format!("/api/k/{}", link["token"].as_str().unwrap());
    let (_, info) = visit(&app, "GET", &base, None).await;
    assert_eq!(info["locked"], true);
    assert_eq!(info["calendars"], json!([]), "not even the names");
    let events = format!("{base}/events?{DECEMBER}");
    let new = json!({"title": "Zed", "starts_at": "2026-12-20T09:00:00Z", "notes": "Room 3"});
    assert_eq!(visit(&app, "GET", &events, None).await.0, 401);
    let add = format!("{base}/events");
    assert_eq!(visit(&app, "POST", &add, Some(new.clone())).await.0, 401);
    let unlock = format!("{base}/unlock");
    let wrong = json!({"password": "wrong"});
    assert_eq!(visit(&app, "POST", &unlock, Some(wrong)).await.0, 401);
    let right = json!({"password": "cake4all"});
    let (_, g) = visit(&app, "POST", &unlock, Some(right)).await;
    let grant = g["grant"].as_str().unwrap();
    let (s, list) = visit(&app, "GET", &format!("{events}&grant={grant}"), None).await;
    assert_eq!((s, titles(&list)), (200, vec!["Play"]));
    let add = format!("{add}?grant={grant}");
    let (s, made) = visit(&app, "POST", &add, Some(new.clone())).await;
    assert_eq!((s, &made["notes"]), (201, &json!("Room 3")));
    let (s, _) = ics(&app, &format!("{base}/calendar.ics?grant={grant}")).await;
    assert_eq!(s, 403);

    // The creator can only read the space now: so can the visitors.
    sqlx::query(
        "UPDATE space_members m SET role = 'read' FROM users u
         WHERE u.id = m.user_id AND u.email = 'ana@example.com'",
    )
    .execute(&db)
    .await
    .unwrap();
    assert_eq!(visit(&app, "POST", &add, Some(new)).await.0, 403);

    // Managers see everyone's links with `all`; others only their own.
    let theirs = ok(&app, "GET", "/api/calendar-shares?all=true", &leo, None).await;
    assert_eq!(theirs, json!([]));
    let all = ok(&app, "GET", "/api/calendar-shares?all=true", &mom, None).await;
    assert_eq!(all[0]["id"], link["id"]);
    assert_eq!(all[0]["mine"], false);
    let uri = format!("/api/calendar-shares/{}", link["id"].as_str().unwrap());
    let r = send(&app, "DELETE", &uri, Some(&leo), None).await;
    assert_eq!(r.status, 404);

    // A household without Calendar shares none.
    let apps = "/api/households/current/apps";
    ok(&app, "PUT", apps, &mom, Some(json!({"enabled": ["money"]}))).await;
    assert_eq!(visit(&app, "GET", &base, None).await.0, 404);
    let on = json!({"enabled": ["money", "calendar"]});
    ok(&app, "PUT", apps, &mom, Some(on)).await;
    assert_eq!(visit(&app, "GET", &base, None).await.0, 200);
    ok(&app, "DELETE", &uri, &mom, None).await;
    assert_eq!(visit(&app, "GET", &base, None).await.0, 404);

    // A child's link waits for a guardian.
    let (s, kid) = share(&app, &leo, json!({"calendar_ids": [family]})).await;
    assert_eq!((s, &kid["status"]), (201, &json!("pending")));
    let base = format!("/api/k/{}", kid["token"].as_str().unwrap());
    assert_eq!(visit(&app, "GET", &base, None).await.0, 404);
    let uri = format!(
        "/api/calendar-shares/{}/decision",
        kid["id"].as_str().unwrap()
    );
    let yes = json!({"approve": true});
    let r = send(&app, "POST", &uri, Some(&leo), Some(yes.clone())).await;
    assert_eq!(r.status, 403);
    ok(&app, "POST", &uri, &mom, Some(yes)).await;
    assert_eq!(visit(&app, "GET", &base, None).await.0, 200);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_link_changes_and_keeps_its_address(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let (ana, _) = join(&app, &mom, "ana@example.com", json!({"role": "member"})).await;
    let child = json!({"role": "member", "profile": "child"});
    let (leo, _) = join(&app, &mom, "leo@example.com", child).await;
    let school = calendar(&app, &mom, "School", "family").await;
    let club = calendar(&app, &mom, "Club", "family").await;
    let private = calendar(&app, &ana, "Private", "mine").await;

    let body = json!({"calendar_ids": [school, private], "password": "cake4all"});
    let (_, link) = share(&app, &ana, body).await;
    let base = format!("/api/k/{}", link["token"].as_str().unwrap());
    let uri = format!("/api/calendar-shares/{}", link["id"].as_str().unwrap());
    let change = |who: &str, body: Value| {
        let (app, uri, who) = (app.clone(), uri.clone(), who.to_string());
        async move {
            let r = send(&app, "PATCH", &uri, Some(&who), Some(body)).await;
            (r.status, r.json)
        }
    };
    // What is left out stays.
    let (s, now) = change(&ana, json!({"name": "Grandparents"})).await;
    assert_eq!(s, 200, "{now:?}");
    assert_eq!(now["name"], "Grandparents");
    assert_eq!(
        (&now["token"], &now["has_password"]),
        (&link["token"], &json!(true))
    );
    assert_eq!(now["calendar_ids"], link["calendar_ids"]);
    let body = json!({"name": null, "password": null, "include_notes": true, "allow_edit": true,
        "allow_download": false, "expires_at": "2999-01-01T00:00:00Z"});
    let (_, now) = change(&ana, body).await;
    assert_eq!(now["has_password"], false);
    assert_eq!(
        (&now["include_notes"], &now["allow_edit"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(now["allow_download"], false);
    let (s, info) = visit(&app, "GET", &base, None).await;
    assert_eq!((s, info["calendars"].as_array().unwrap().len()), (200, 2));

    // A manager changes it too, without losing what they don't see, nor adding it.
    let (s, now) = change(&mom, json!({"calendar_ids": [club]})).await;
    assert_eq!((s, &now["calendar_ids"]), (200, &json!([club])), "{now:?}");
    let (_, info) = visit(&app, "GET", &base, None).await;
    let shown = info["calendars"].to_string();
    assert!(shown.contains("Private") && shown.contains("Club") && !shown.contains("School"));
    let hers = calendar(&app, &mom, "Hers", "mine").await;
    assert_eq!(change(&mom, json!({"calendar_ids": [hers]})).await.0, 404);
    assert_eq!(change(&ana, json!({"calendar_ids": [hers]})).await.0, 404);
    assert_eq!(change(&ana, json!({"calendar_ids": []})).await.0, 400);
    assert_eq!(change(&ana, json!({"password": "abc"})).await.0, 400);
    let past = json!({"expires_at": "2020-01-01T00:00:00Z"});
    assert_eq!(change(&ana, past).await.0, 400);
    assert_eq!(change(&leo, json!({"name": "Mine"})).await.0, 404);

    // Stopped first, then deleted for good; never changed again.
    let gone = format!("{uri}?forever=true");
    assert_eq!(
        send(&app, "DELETE", &gone, Some(&ana), None).await.status,
        409
    );
    ok(&app, "DELETE", &uri, &ana, None).await;
    assert_eq!(change(&ana, json!({"name": "Back"})).await.0, 404);
    assert_eq!(
        send(&app, "DELETE", &gone, Some(&leo), None).await.status,
        404
    );
    ok(&app, "DELETE", &gone, &ana, None).await;
    let left = ok(&app, "GET", "/api/calendar-shares", &ana, None).await;
    assert_eq!(left, json!([]));
    assert_eq!(visit(&app, "GET", &base, None).await.0, 404);

    // A child's approved link waits again once it opens wider, not when it closes.
    let (_, kid) = share(&app, &leo, json!({"calendar_ids": [school]})).await;
    let uri = format!("/api/calendar-shares/{}", kid["id"].as_str().unwrap());
    let yes = Some(json!({"approve": true}));
    let decide = format!("{uri}/decision");
    ok(&app, "POST", &decide, &mom, yes.clone()).await;
    let narrower = json!({"allow_download": false, "expires_at": "2999-01-01T00:00:00Z",
        "password": "cake4all"});
    let now = ok(&app, "PATCH", &uri, &leo, Some(narrower)).await;
    assert_eq!(now["status"], "active");
    for wider in [
        json!({"calendar_ids": [school, club]}),
        json!({"include_notes": true}),
        json!({"password": null}),
        json!({"expires_at": null}),
    ] {
        let now = ok(&app, "PATCH", &uri, &leo, Some(wider.clone())).await;
        assert_eq!(now["status"], "pending", "{wider}");
        ok(&app, "POST", &decide, &mom, yes.clone()).await;
    }
}
