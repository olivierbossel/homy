//! Todo's extras: tasks that repeat, messages, files, templates, the calendar and links.
use crate::caldav::{Sent, fake_telegram};
use crate::common;
use crate::contacts::multipart;
use crate::guests::join;
use crate::todo::{Person, household, id, list, ok, space_with, task, titles};
use axum::{Router, body::Body, http::Request};
use chrono::{Days, NaiveDate, TimeZone, Utc};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// The tasks of a list called `title`, those to do first.
async fn called(app: &Router, p: &Person, list: &str, title: &str) -> Vec<Value> {
    let d = ok(
        app,
        p,
        200,
        "GET",
        &format!("/todo/lists/{list}"),
        json!(null),
    )
    .await;
    let all = d["tasks"].as_array().unwrap();
    all.iter()
        .filter(|t| t["title"] == title)
        .cloned()
        .collect()
}

async fn done(app: &Router, p: &Person, task: &str, done: bool) -> Value {
    let path = format!("/todo/tasks/{task}/done");
    ok(app, p, 200, "PUT", &path, json!({"done": done})).await
}

async fn attach(app: &Router, p: &Person, task: &str, name: &str, bytes: &[u8]) -> (u16, Value) {
    multipart(
        app,
        &p.token,
        &format!("/api/todo/tasks/{task}/files"),
        name,
        bytes,
    )
    .await
}

async fn bytes(app: &Router, token: Option<&str>, uri: &str) -> (u16, Vec<u8>) {
    let mut req = Request::get(uri);
    if let Some(t) = token {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    let (status, _, body) = send_raw(app, req.body(Body::empty()).unwrap()).await;
    (status, body)
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_task_that_repeats_makes_the_next(db: PgPool) {
    let app = test_app(db.clone());
    let [mom, ..] = household(&app).await;
    let l = list(&app, &mom, "House", "mine").await;
    let today = Utc::now().date_naive();
    let due = today + Days::new(3);
    let weekly = json!({"every": 1, "unit": "week"});
    let add = format!("/todo/lists/{l}/tasks");
    for wrong in [
        json!({"title": "x", "repeat": weekly}),
        json!({"title": "x", "due_date": due, "repeat": {"every": 0, "unit": "day"}}),
    ] {
        ok(&app, &mom, 400, "POST", &add, json!({"tasks": [wrong]})).await;
    }
    let bins = json!({"title": "Bins", "due_date": due, "due_time": "19:00", "repeat": weekly});
    let bins = task(&app, &mom, &l, bins).await;
    let part = json!({"title": "Glass", "parent_id": bins, "due_date": due});
    let part = task(&app, &mom, &l, part).await;
    let sub = json!({"repeat": weekly});
    ok(
        &app,
        &mom,
        400,
        "PATCH",
        &format!("/todo/tasks/{part}"),
        sub,
    )
    .await;
    assert_eq!(
        attach(&app, &mom, &bins, "days.txt", b"tuesday").await.0,
        201
    );

    // Done twice by two clicks: one next task, with its sub-task to do and its file.
    done(&app, &mom, &bins, true).await;
    done(&app, &mom, &bins, true).await;
    let both = called(&app, &mom, &l, "Bins").await;
    assert_eq!(both.len(), 2);
    let next = &both[0];
    assert_eq!(next["due_date"], json!(due + Days::new(7)));
    assert_eq!(next["due_time"], "19:00:00");
    assert_eq!(
        next["repeat"],
        json!({"every": 1, "unit": "week", "from": "due"})
    );
    assert_eq!(next["attachment_count"], 1);
    let glass = called(&app, &mom, &l, "Glass").await;
    assert_eq!(glass.len(), 2);
    assert_eq!(glass[0]["parent_id"], next["id"]);
    assert_eq!(
        (&glass[0]["completed_at"], &glass[0]["due_date"]),
        (&json!(null), &json!(due + Days::new(7)))
    );

    // Undone, the next one goes, and the file stays.
    done(&app, &mom, &bins, false).await;
    assert_eq!(called(&app, &mom, &l, "Bins").await.len(), 1);
    assert_eq!(called(&app, &mom, &l, "Glass").await.len(), 1);
    let one = ok(
        &app,
        &mom,
        200,
        "GET",
        &format!("/todo/tasks/{bins}"),
        json!(null),
    )
    .await;
    let file = format!("/api/todo/files/{}", id(&one["attachments"][0]));
    assert_eq!(
        bytes(&app, Some(&mom.token), &file).await,
        (200, b"tuesday".to_vec())
    );

    // Changed since, it stays, and only one of them repeats.
    done(&app, &mom, &bins, true).await;
    let next = id(&called(&app, &mom, &l, "Bins").await[0]);
    let path = format!("/todo/tasks/{next}");
    ok(&app, &mom, 200, "PATCH", &path, json!({"priority": "high"})).await;
    let back = done(&app, &mom, &bins, false).await;
    assert_eq!(back["repeat"], json!(null));
    assert_eq!(called(&app, &mom, &l, "Bins").await.len(), 2);
    // Both gone, the file is too.
    for t in [&bins, &next] {
        let path = format!("/todo/tasks/{t}");
        ok(&app, &mom, 204, "DELETE", &path, json!(null)).await;
    }
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM files WHERE filename = 'days.txt'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(left, 0);

    // The 31st comes back after a shorter month; without a day it doesn't repeat.
    let year = (2031..).find(|y| *y > 2030).unwrap();
    let jan = NaiveDate::from_ymd_opt(year, 1, 31).unwrap();
    let rent = json!({"title": "Rent", "due_date": jan, "repeat": {"every": 1, "unit": "month"}});
    let mut rent = task(&app, &mom, &l, rent).await;
    for day in ["2031-02-28", "2031-03-31"] {
        done(&app, &mom, &rent, true).await;
        let next = called(&app, &mom, &l, "Rent").await.remove(0);
        assert_eq!(next["due_date"], day);
        rent = id(&next);
    }
    let path = format!("/todo/tasks/{rent}");
    let t = ok(&app, &mom, 200, "PATCH", &path, json!({"due_date": null})).await;
    assert_eq!((&t["repeat"], &t["due_time"]), (&json!(null), &json!(null)));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn chats_hear_of_the_members_tasks(db: PgPool) {
    let sent: Sent = Default::default();
    let tg = fake_telegram(sent.clone()).await;
    let (app, state) = test_app_with_state(db.clone(), &[("HOMY_TELEGRAM_API", &tg)]);
    let [mom, dad, lea] = household(&app).await;
    let token = json!({"token": "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZ"});
    ok(&app, &mom, 200, "PUT", "/channels/telegram", token).await;
    let me = ok(&app, &mom, 200, "GET", "/me", json!(null)).await;
    let hid: Uuid = me["current_household_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    for (p, chat) in [(&mom, "1"), (&dad, "2")] {
        sqlx::query(
            "INSERT INTO channel_links (id, household_id, user_id, channel, external_id, lang, tz)
             VALUES ($1, $2, $3, 'telegram', $4, 'en', 'Europe/Zurich')",
        )
        .bind(Uuid::now_v7())
        .bind(hid)
        .bind(p.id.parse::<Uuid>().unwrap())
        .bind(chat)
        .execute(&db)
        .await
        .unwrap();
    }
    let apis = &state.config.channels;
    let run = async |now| {
        homy_core::todo::notices::run_due(&db, apis, now)
            .await
            .unwrap()
    };
    // What each chat got since the last look.
    let got = || -> Vec<(String, String)> {
        let mut all: Vec<_> = (sent.lock().unwrap().drain(..))
            .map(|m| {
                let text = |k: &str| m[k].as_str().unwrap().to_string();
                (text("chat_id"), text("text"))
            })
            .collect();
        all.sort();
        all
    };
    let zurich = |h, m| {
        chrono_tz::Europe::Zurich
            .with_ymd_and_hms(2031, 5, 6, h, m, 0)
            .unwrap()
            .to_utc()
    };
    // A quiet moment, where nothing is due.
    let night = zurich(2, 0);

    let l = list(&app, &mom, "House", "family").await;
    let own = list(&app, &mom, "Own", "mine").await;
    let day = "2031-05-06";
    let new =
        json!({"title": "Plumber", "assignee_id": dad.id, "due_date": day, "due_time": "14:00"});
    let plumber = task(&app, &mom, &l, new).await;
    task(&app, &mom, &l, json!({"title": "Shared", "due_date": day})).await;
    let tax = json!({"title": "Taxes", "due_date": day});
    let tax = task(&app, &mom, &own, tax).await;
    // Hers, by herself: nothing to say.
    task(
        &app,
        &mom,
        &l,
        json!({"title": "Hers", "assignee_id": mom.id}),
    )
    .await;
    // Given and taken back before it is told.
    let oops = task(
        &app,
        &mom,
        &l,
        json!({"title": "Oops", "assignee_id": dad.id}),
    )
    .await;
    let path = format!("/todo/tasks/{oops}");
    ok(
        &app,
        &mom,
        200,
        "PATCH",
        &path,
        json!({"assignee_id": null}),
    )
    .await;
    let (a, b) = tokio::join!(run(night), run(night));
    assert_eq!(a + b, 1);
    let g = got();
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].0, "2");
    assert!(g[0].1.contains("gave you “Plumber” (House)"), "{g:?}");

    // Mom made it, Dad does it, Léa writes: both hear of it, and Léa has no chat.
    let comments = format!("/todo/tasks/{plumber}/comments");
    ok(
        &app,
        &lea,
        201,
        "POST",
        &comments,
        json!({"body": "The tap\ntoo"}),
    )
    .await;
    assert_eq!(run(night).await, 2);
    let g = got();
    assert!(
        g.iter().all(|m| m.1.contains("“Plumber”: The tap too")),
        "{g:?}"
    );
    ok(&app, &dad, 201, "POST", &comments, json!({"body": "Yes"})).await;
    assert_eq!(run(night).await, 1);
    assert_eq!(got()[0].0, "1");

    // Due: without a time at 9:00, with one at that time; each once, to whoever does it.
    assert_eq!(run(zurich(8, 59)).await, 0);
    let (a, b) = tokio::join!(run(zurich(9, 0)), run(zurich(9, 1)));
    assert_eq!(a + b, 1);
    let g = got();
    assert!(
        g[0].0 == "1" && g[0].1.contains("Taxes · today (Own)"),
        "{g:?}"
    );
    assert!(!g[0].1.contains("Shared"), "{g:?}");
    assert_eq!(run(zurich(14, 2)).await, 1);
    let g = got();
    assert!(g[0].0 == "2" && g[0].1.contains("Plumber · 14:00"), "{g:?}");
    assert_eq!(run(zurich(14, 3)).await, 0);
    // At another time it is told again; done, or too late, it isn't.
    let path = format!("/todo/tasks/{tax}");
    ok(
        &app,
        &mom,
        200,
        "PATCH",
        &path,
        json!({"due_time": "16:00"}),
    )
    .await;
    assert_eq!(run(zurich(16, 20)).await, 0);
    assert_eq!(run(zurich(16, 0)).await, 1);
    ok(
        &app,
        &mom,
        200,
        "PATCH",
        &path,
        json!({"due_time": "17:00"}),
    )
    .await;
    done(&app, &mom, &tax, true).await;
    assert_eq!(run(zurich(17, 0)).await, 0);
    got();

    // Turned off, Dad's chat stays quiet.
    let s = ok(&app, &dad, 200, "GET", "/todo/messages", json!(null)).await;
    assert_eq!(
        s,
        json!({"on": true, "linked_chats": 1, "channels_allowed": true})
    );
    ok(
        &app,
        &dad,
        200,
        "PUT",
        "/todo/messages",
        json!({"on": false}),
    )
    .await;
    task(
        &app,
        &mom,
        &l,
        json!({"title": "Lamp", "assignee_id": dad.id}),
    )
    .await;
    assert_eq!(run(night).await, 0);
    // On again, what it missed is not told.
    ok(
        &app,
        &dad,
        200,
        "PUT",
        "/todo/messages",
        json!({"on": true}),
    )
    .await;
    assert_eq!(run(night).await, 0);
    assert!(got().is_empty());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn files_of_a_task(db: PgPool) {
    let app = test_app(db.clone());
    let [mom, dad, lea] = household(&app).await;
    let shared = space_with(&app, &mom, &dad).await;
    let l = list(&app, &mom, "Trip", "mine").await;
    let t = task(&app, &mom, &l, json!({"title": "Tickets"})).await;
    let part = task(&app, &mom, &l, json!({"title": "Print", "parent_id": t})).await;
    assert_eq!(attach(&app, &mom, &part, "a.txt", b"a").await.0, 400);
    let (s, f) = attach(&app, &mom, &t, "tickets.txt", b"seat 12").await;
    assert_eq!(s, 201, "{f:?}");
    assert_eq!(
        (&f["name"], &f["size_bytes"]),
        (&json!("tickets.txt"), &json!(7))
    );
    let file = format!("/todo/files/{}", id(&f));
    assert_eq!(
        bytes(&app, Some(&dad.token), &format!("/api{file}"))
            .await
            .0,
        404
    );
    assert_eq!(attach(&app, &dad, &t, "b.txt", b"b").await.0, 404);

    // It follows the list to another space, and counts there.
    let space = async || -> Uuid {
        sqlx::query_scalar("SELECT space_id FROM files WHERE filename = 'tickets.txt'")
            .fetch_one(&db)
            .await
            .unwrap()
    };
    let path = format!("/todo/lists/{l}");
    ok(&app, &mom, 200, "PATCH", &path, json!({"space": shared})).await;
    assert_eq!(space().await.to_string(), shared);
    let got = bytes(&app, Some(&dad.token), &format!("/api{file}")).await;
    assert_eq!(got, (200, b"seat 12".to_vec()));
    // A task that moves takes it along.
    let own = list(&app, &mom, "Own", "mine").await;
    let to = json!({"list_id": own});
    ok(
        &app,
        &mom,
        200,
        "POST",
        &format!("/todo/tasks/{t}/move"),
        to,
    )
    .await;
    assert_ne!(space().await.to_string(), shared);
    ok(&app, &dad, 404, "DELETE", &file, json!(null)).await;
    ok(&app, &lea, 404, "GET", &file, json!(null)).await;

    ok(&app, &mom, 204, "DELETE", &file, json!(null)).await;
    let files = async || -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM files")
            .fetch_one(&db)
            .await
            .unwrap()
    };
    assert_eq!(files().await, 0);
    // With its list too.
    attach(&app, &mom, &t, "c.txt", b"c").await;
    assert_eq!(files().await, 1);
    ok(
        &app,
        &mom,
        204,
        "DELETE",
        &format!("/todo/lists/{own}"),
        json!(null),
    )
    .await;
    assert_eq!(files().await, 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn lists_start_from_templates(db: PgPool) {
    let app = test_app(db);
    let [mom, dad, _] = household(&app).await;
    let l = list(&app, &mom, "Skiing", "family").await;
    let section = json!({"name": "Bags"});
    let bags = format!("/todo/lists/{l}/sections");
    let bags = id(&ok(&app, &mom, 201, "POST", &bags, section).await);
    let today = Utc::now().date_naive();
    let new = json!({"title": "Pack", "section_id": bags, "assignee_id": dad.id, "priority": "high",
        "description": "Gloves", "due_date": today, "repeat": {"every": 1, "unit": "year"}});
    let pack = task(&app, &mom, &l, new).await;
    task(&app, &mom, &l, json!({"title": "Socks", "parent_id": pack})).await;
    let c = format!("/todo/tasks/{pack}/comments");
    ok(&app, &mom, 201, "POST", &c, json!({"body": "soon"})).await;
    attach(&app, &mom, &pack, "list.txt", b"x").await;
    done(&app, &mom, &pack, true).await;

    let copy = format!("/todo/lists/{l}/copy");
    let as_template = json!({"name": "Ski trip", "space": "family", "template": true});
    let t = ok(&app, &mom, 201, "POST", &copy, as_template).await;
    assert_eq!(
        (&t["template"], &t["open_count"]),
        (&json!(true), &json!(1))
    );
    let t = id(&t);
    // It is among the templates, and in no list of lists nor of tasks.
    let all = ok(&app, &dad, 200, "GET", "/todo/lists", json!(null)).await;
    assert_eq!(all.as_array().unwrap().len(), 1);
    let all = ok(&app, &dad, 200, "GET", "/todo/templates", json!(null)).await;
    assert_eq!(all[0]["name"], "Ski trip");

    let d = ok(
        &app,
        &dad,
        200,
        "GET",
        &format!("/todo/lists/{t}"),
        json!(null),
    )
    .await;
    let tasks = d["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 2, "{tasks:?}");
    let pack = tasks.iter().find(|t| t["title"] == "Pack").unwrap();
    assert_eq!(pack["section_id"], d["sections"][0]["id"]);
    assert_eq!(
        (&pack["priority"], &pack["description"]),
        (&json!("high"), &json!("Gloves"))
    );
    for none in ["assignee_id", "due_date", "repeat", "completed_at"] {
        assert_eq!(pack[none], json!(null), "{none}");
    }
    assert_eq!(
        (&pack["comment_count"], &pack["attachment_count"]),
        (&json!(0), &json!(0))
    );
    let socks = tasks.iter().find(|t| t["title"] == "Socks").unwrap();
    assert_eq!(socks["parent_id"], pack["id"]);

    // Its tasks have no people, days nor ticks, and stay in it.
    let one = format!("/todo/tasks/{}", id(pack));
    for wrong in [json!({"assignee_id": dad.id}), json!({"due_date": today})] {
        ok(&app, &mom, 400, "PATCH", &one, wrong).await;
    }
    ok(
        &app,
        &mom,
        400,
        "PUT",
        &format!("{one}/done"),
        json!({"done": true}),
    )
    .await;
    ok(
        &app,
        &mom,
        400,
        "POST",
        &format!("{one}/move"),
        json!({"list_id": l}),
    )
    .await;
    let share = json!({"list_id": t});
    ok(&app, &mom, 404, "POST", "/todo-shares", share).await;

    // Dad starts a list of his own from it.
    let copy = format!("/todo/lists/{t}/copy");
    let mine = ok(
        &app,
        &dad,
        201,
        "POST",
        &copy,
        json!({"name": "Verbier", "space": "mine"}),
    )
    .await;
    assert_eq!(
        (&mine["template"], &mine["open_count"]),
        (&json!(false), &json!(1))
    );
    let path = format!("/todo/lists/{}", id(&mine));
    ok(&app, &mom, 404, "GET", &path, json!(null)).await;
    ok(
        &app,
        &mom,
        404,
        "POST",
        &format!("{path}/copy"),
        json!({"name": "x"}),
    )
    .await;
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_calendar_shows_tasks_when_asked(db: PgPool) {
    let app = test_app(db);
    let [mom, dad, _] = household(&app).await;
    let l = list(&app, &mom, "House", "family").await;
    let own = list(&app, &mom, "Own", "mine").await;
    let day = "2031-05-06";
    let timed = json!({"title": "Plumber", "due_date": day, "due_time": "14:00"});
    task(&app, &mom, &l, timed).await;
    let tax = task(&app, &mom, &own, json!({"title": "Taxes", "due_date": day})).await;
    let gone = task(&app, &mom, &l, json!({"title": "Gone", "due_date": day})).await;
    done(&app, &mom, &gone, true).await;
    task(&app, &mom, &l, json!({"title": "Undated"})).await;

    let plain = "/events?from=2031-05-01&to=2031-05-31&tz=Europe/Zurich";
    let url = format!("{plain}&todo=true");
    assert_eq!(
        ok(&app, &mom, 200, "GET", plain, json!(null)).await,
        json!([])
    );
    let items = ok(&app, &mom, 200, "GET", &url, json!(null)).await;
    assert_eq!(titles(&items), ["Taxes", "Plumber"]);
    assert_eq!(
        (&items[0]["kind"], &items[0]["ref_id"]),
        (&json!("todo"), &json!(tax))
    );
    assert_eq!(items[0]["all_day"], true);
    assert_eq!(items[1]["starts_at"], "2031-05-06T12:00:00Z");
    let his = ok(&app, &dad, 200, "GET", &url, json!(null)).await;
    assert_eq!(titles(&his), ["Plumber"]);
    let apps = json!({"enabled": ["calendar"]});
    ok(&app, &mom, 200, "PUT", "/households/current/apps", apps).await;
    assert_eq!(
        ok(&app, &mom, 200, "GET", &url, json!(null)).await,
        json!([])
    );
}

/// A visitor's request: no account.
async fn visit(app: &Router, method: &str, uri: &str, body: Value) -> (u16, Value) {
    let r = send(app, method, uri, None, (!body.is_null()).then_some(body)).await;
    (r.status, r.json)
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_link_shows_one_list(db: PgPool) {
    let app = test_app(db);
    let [mom, dad, _] = household(&app).await;
    let l = list(&app, &mom, "Party", "mine").await;
    let other = list(&app, &mom, "Secret", "mine").await;
    let secret = task(&app, &mom, &other, json!({"title": "Hidden"})).await;
    let new = json!({"title": "Cake", "description": "no nuts", "assignee_id": mom.id,
        "due_date": "2031-05-06", "priority": "high"});
    let cake = task(&app, &mom, &l, new).await;
    let c = format!("/todo/tasks/{cake}/comments");
    ok(
        &app,
        &mom,
        201,
        "POST",
        &c,
        json!({"body": "from the baker"}),
    )
    .await;
    let (_, f) = attach(&app, &mom, &cake, "recipe.txt", b"flour").await;

    ok(
        &app,
        &dad,
        404,
        "POST",
        "/todo-shares",
        json!({"list_id": l}),
    )
    .await;
    let link = ok(
        &app,
        &mom,
        201,
        "POST",
        "/todo-shares",
        json!({"list_id": l}),
    )
    .await;
    assert_eq!(
        (&link["name"], &link["status"]),
        (&json!("Party"), &json!("active"))
    );
    let base = format!("/api/t/{}", link["token"].as_str().unwrap());
    let (s, info) = visit(&app, "GET", &base, json!(null)).await;
    assert_eq!(
        (s, &info["name"], &info["can_edit"]),
        (200, &json!("Party"), &json!(false))
    );
    let tasks = format!("{base}/tasks");
    let (_, seen) = visit(&app, "GET", &tasks, json!(null)).await;
    let t = &seen["tasks"][0];
    assert_eq!(
        (&t["title"], &t["due_date"]),
        (&json!("Cake"), &json!("2031-05-06"))
    );
    let text = seen.to_string();
    for hidden in ["no nuts", "baker", "recipe", "Hidden", &mom.id] {
        assert!(!text.contains(hidden), "{hidden}: {text}");
    }
    assert_eq!(t["assignee_name"], json!(null));
    let file = format!("{base}/files/{}", id(&f));
    assert_eq!(bytes(&app, None, &file).await.0, 404);
    // It only shows.
    let tick = format!("{tasks}/{cake}/done");
    let yes = json!({"done": true});
    assert_eq!(visit(&app, "PUT", &tick, yes.clone()).await.0, 403);
    assert_eq!(
        visit(&app, "POST", &tasks, json!({"title": "Hi"})).await.0,
        403
    );

    // With details, and changes allowed.
    let uri = format!("/todo-shares/{}", id(&link));
    ok(&app, &dad, 404, "PATCH", &uri, json!({"allow_edit": true})).await;
    let wider = json!({"allow_edit": true, "include_details": true, "name": "Our party"});
    let now = ok(&app, &mom, 200, "PATCH", &uri, wider).await;
    assert_eq!(now["token"], link["token"]);
    let (_, info) = visit(&app, "GET", &base, json!(null)).await;
    assert_eq!(
        (&info["name"], &info["can_edit"]),
        (&json!("Our party"), &json!(true))
    );
    let (_, seen) = visit(&app, "GET", &tasks, json!(null)).await;
    let t = &seen["tasks"][0];
    assert_eq!(t["description"], "no nuts");
    assert_eq!(t["comments"][0]["body"], "from the baker");
    assert_eq!(t["files"][0]["name"], "recipe.txt");
    assert_eq!(bytes(&app, None, &file).await, (200, b"flour".to_vec()));
    let (s, t) = visit(&app, "PUT", &tick, yes.clone()).await;
    assert_eq!((s, &t["done"]), (200, &json!(true)));
    let (s, _) = visit(&app, "POST", &tasks, json!({"title": "Candles"})).await;
    assert_eq!(s, 201);
    // Nothing of another list, even by its id.
    let theirs = format!("{tasks}/{secret}/done");
    assert_eq!(visit(&app, "PUT", &theirs, yes.clone()).await.0, 404);
    // Mom sees what was done, by nobody of the household.
    let d = ok(
        &app,
        &mom,
        200,
        "GET",
        &format!("/todo/lists/{l}"),
        json!(null),
    )
    .await;
    assert_eq!(titles(&d["tasks"]), ["Candles", "Cake"]);
    assert_eq!(d["tasks"][1]["completed_by_name"], json!(null));

    // A password: locked, it says nothing.
    ok(
        &app,
        &mom,
        200,
        "PATCH",
        &uri,
        json!({"password": "balloon"}),
    )
    .await;
    let (_, info) = visit(&app, "GET", &base, json!(null)).await;
    assert_eq!((&info["locked"], &info["name"]), (&json!(true), &json!("")));
    assert_eq!(info["can_edit"], false);
    assert_eq!(visit(&app, "GET", &tasks, json!(null)).await.0, 401);
    assert_eq!(visit(&app, "PUT", &tick, yes).await.0, 401);
    assert_eq!(bytes(&app, None, &file).await.0, 401);
    let unlock = format!("{base}/unlock");
    let wrong = json!({"password": "nope"});
    assert_eq!(visit(&app, "POST", &unlock, wrong).await.0, 401);
    let (_, g) = visit(&app, "POST", &unlock, json!({"password": "balloon"})).await;
    let open = format!("{tasks}?grant={}", g["grant"].as_str().unwrap());
    assert_eq!(visit(&app, "GET", &open, json!(null)).await.0, 200);

    // Over: past its end is refused, then stopped, then deleted.
    let past = json!({"expires_at": "2020-01-01T00:00:00Z"});
    ok(&app, &mom, 400, "PATCH", &uri, past).await;
    let forever = format!("{uri}?forever=true");
    ok(&app, &mom, 409, "DELETE", &forever, json!(null)).await;
    ok(&app, &mom, 204, "DELETE", &uri, json!(null)).await;
    assert_eq!(visit(&app, "GET", &base, json!(null)).await.0, 404);
    let mine = ok(&app, &mom, 200, "GET", "/todo-shares", json!(null)).await;
    assert_eq!(mine[0]["status"], "revoked");
    assert_eq!(mine[0]["views"], 2);
    ok(&app, &mom, 204, "DELETE", &forever, json!(null)).await;
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_link_sees_what_its_creator_sees(db: PgPool) {
    let app = test_app(db);
    let [mom, dad, _] = household(&app).await;
    let l = list(&app, &mom, "Garden", "family").await;
    let link = json!({"list_id": l, "allow_edit": true});
    let link = ok(&app, &dad, 201, "POST", "/todo-shares", link).await;
    let base = format!("/api/t/{}", link["token"].as_str().unwrap());
    let status = async || visit(&app, "GET", &base, json!(null)).await.0;
    assert_eq!(status().await, 200);
    // The list goes where Dad doesn't see it, and comes back.
    let path = format!("/todo/lists/{l}");
    ok(&app, &mom, 200, "PATCH", &path, json!({"space": "mine"})).await;
    assert_eq!(status().await, 404);
    ok(&app, &mom, 200, "PATCH", &path, json!({"space": "family"})).await;
    assert_eq!(status().await, 200);
    let apps = "/households/current/apps";
    ok(
        &app,
        &mom,
        200,
        "PUT",
        apps,
        json!({"enabled": ["calendar"]}),
    )
    .await;
    assert_eq!(status().await, 404);
    ok(
        &app,
        &mom,
        200,
        "PUT",
        apps,
        json!({"enabled": ["calendar", "todo"]}),
    )
    .await;
    // Mom manages every link of the household.
    let all = ok(&app, &mom, 200, "GET", "/todo-shares?all=true", json!(null)).await;
    assert_eq!(
        (&all[0]["mine"], &all[0]["list"]),
        (&json!(false), &json!("Garden"))
    );
    ok(&app, &mom, 204, "DELETE", &path, json!(null)).await;
    assert_eq!(status().await, 404);

    // A child's link waits for a guardian; guests make none.
    let l = list(&app, &mom, "Garden", "family").await;
    let child = json!({"role": "member", "profile": "child"});
    let (leo, leo_id) = join(&app, &mom.token, "leo@example.com", child).await;
    let leo = Person {
        token: leo,
        id: leo_id,
    };
    let link = ok(
        &app,
        &leo,
        201,
        "POST",
        "/todo-shares",
        json!({"list_id": l}),
    )
    .await;
    assert_eq!(link["status"], "pending");
    let base = format!("/api/t/{}", link["token"].as_str().unwrap());
    assert_eq!(visit(&app, "GET", &base, json!(null)).await.0, 404);
    let decide = format!("/todo-shares/{}/decision", id(&link));
    let yes = json!({"approve": true});
    ok(&app, &leo, 403, "POST", &decide, yes.clone()).await;
    ok(&app, &mom, 204, "POST", &decide, yes).await;
    assert_eq!(visit(&app, "GET", &base, json!(null)).await.0, 200);
    let wider = json!({"include_details": true});
    let uri = format!("/todo-shares/{}", id(&link));
    let asks = ok(&app, &leo, 200, "PATCH", &uri, wider).await;
    assert_eq!(asks["status"], "pending");
}
