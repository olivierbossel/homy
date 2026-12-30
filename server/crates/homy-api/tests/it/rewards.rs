//! Rewards: each way to win, who agrees, who sees and gives what, and pocket money.

use crate::chores::family;
use crate::common;
use crate::households_multi::send_in;
use crate::todo::{Person, call, list, ok};
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

const DAY: &str = "today=2026-12-22";

/// Mom (the owner), Ana (an adult) and Léo (a child).
async fn home(app: &Router) -> [Person; 3] {
    let (mom, ana, leo, leo_id) = family(app).await;
    let mut ids = vec![];
    for t in [&mom, &ana] {
        let me = send(app, "GET", "/api/me", Some(t), None).await;
        ids.push(me.json["user"]["id"].as_str().unwrap().to_string());
    }
    let p = |token, id| Person { token, id };
    let ana_id = ids.pop().unwrap();
    [p(mom, ids.pop().unwrap()), p(ana, ana_id), p(leo, leo_id)]
}

async fn page(app: &Router, p: &Person, of: &Person) -> Value {
    let uri = format!("/rewards?member={}&{DAY}", of.id);
    ok(app, p, 200, "GET", &uri, json!(null)).await
}

async fn offer(app: &Router, p: &Person, body: Value) -> String {
    let r = ok(app, p, 201, "POST", &format!("/rewards?{DAY}"), body).await;
    r["id"].as_str().unwrap().to_string()
}

async fn progress(app: &Router, p: &Person, id: &str, count: i32, status: u16) {
    let uri = format!("/rewards/{id}/progress?{DAY}");
    ok(app, p, status, "POST", &uri, json!({"count": count})).await;
}

async fn chore(app: &Router, mom: &Person, body: Value) -> String {
    let r = ok(app, mom, 201, "POST", "/chores", body).await;
    r["id"].as_str().unwrap().to_string()
}

/// `p` ticks a chore on a day of December.
async fn tick(app: &Router, p: &Person, chore: &str, day: u32) {
    let uri = format!("/chores/{chore}/done?today=2026-12-{day:02}");
    ok(app, p, 204, "POST", &uri, json!(null)).await;
}

fn len(v: &Value) -> usize {
    v.as_array().unwrap().len()
}

/// The entries of one kind in someone's Inbox.
async fn inbox(app: &Router, p: &Person, kind: &str) -> Vec<Value> {
    let r = ok(app, p, 200, "GET", "/inbox/feed", json!(null)).await;
    let all = r["entries"].as_array().unwrap().iter();
    all.map(|e| e["thing"].clone())
        .filter(|t| t["kind"] == kind)
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_challenge_waits_for_a_parent_then_its_prize_is_given(db: PgPool) {
    let app = test_app(db);
    let [mom, ana, leo] = home(&app).await;
    let books = json!({"kind": "challenge", "title": "Read 3 books", "user_id": leo.id, "target": 3,
        "reward": {"prize": "Cinema tickets"}});
    // Neither a child nor another adult offers anything to a child.
    for p in [&ana, &leo] {
        ok(&app, p, 403, "POST", "/rewards", books.clone()).await;
    }
    let id = offer(&app, &mom, books).await;

    progress(&app, &leo, &id, 2, 204).await;
    let p = page(&app, &leo, &leo).await;
    assert_eq!(p["to_win"][0]["progress"], 2);
    assert_eq!(p["to_win"][0]["can_manage"], false);
    progress(&app, &leo, &id, 3, 204).await;
    assert_eq!(
        page(&app, &leo, &leo).await["to_win"][0]["state"],
        "waiting"
    );

    // Only a parent is asked, and may answer.
    assert!(inbox(&app, &leo, "reward").await.is_empty());
    let asked = inbox(&app, &mom, "reward").await;
    assert_eq!(asked.len(), 1);
    let win = asked[0]["win"]["id"].as_str().unwrap().to_string();
    let uri = format!("/rewards/wins/{win}?{DAY}");
    ok(&app, &leo, 403, "POST", &uri, json!({"approve": true})).await;

    // Not yet: he can say so again.
    ok(&app, &mom, 204, "POST", &uri, json!({"approve": false})).await;
    assert_eq!(
        page(&app, &leo, &leo).await["to_win"][0]["state"],
        "rejected"
    );
    progress(&app, &leo, &id, 3, 204).await;
    ok(&app, &mom, 204, "POST", &uri, json!({"approve": true})).await;
    progress(&app, &leo, &id, 3, 409).await;
    let p = page(&app, &leo, &leo).await;
    assert_eq!(len(&p["to_win"]), 0);
    assert_eq!(p["won"][0]["prize"], "Cinema tickets");
    assert_eq!(p["pocket"]["balance_minor"], 0);
    assert_eq!(inbox(&app, &leo, "won").await.len(), 1);

    // The prize is handed over by a parent.
    let given = format!("/rewards/wins/{win}/given");
    ok(&app, &leo, 403, "POST", &given, json!(null)).await;
    ok(&app, &ana, 404, "POST", &given, json!(null)).await;
    assert_eq!(len(&page(&app, &mom, &mom).await["to_give"]), 1);
    ok(&app, &mom, 204, "POST", &given, json!(null)).await;
    assert_eq!(len(&page(&app, &mom, &mom).await["to_give"]), 0);
    assert!(page(&app, &leo, &leo).await["won"][0]["given_at"].is_string());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_adults_page_is_their_own(db: PgPool) {
    let app = test_app(db);
    let [mom, ana, leo] = home(&app).await;
    for (who, of) in [(&mom, &ana), (&leo, &ana), (&ana, &leo), (&ana, &mom)] {
        let uri = format!("/rewards?member={}", of.id);
        ok(&app, who, 404, "GET", &uri, json!(null)).await;
        let uri = format!("/pocket/{}/entries", of.id);
        ok(&app, who, 404, "GET", &uri, json!(null)).await;
    }
    assert_eq!(len(&page(&app, &mom, &leo).await["people"]), 2);

    // What she offers herself is won at once, and nobody else hears of it.
    let run = json!({"kind": "challenge", "title": "Run 10 km", "user_id": ana.id,
        "reward": {"prize": "New shoes"}});
    let own = offer(&app, &ana, run).await;
    ok(
        &app,
        &mom,
        404,
        "PATCH",
        &format!("/rewards/{own}"),
        json!({"title": "x"}),
    )
    .await;
    progress(&app, &ana, &own, 1, 204).await;
    assert_eq!(page(&app, &ana, &ana).await["won"][0]["title"], "Run 10 km");
    let p = page(&app, &mom, &mom).await;
    assert_eq!((len(&p["to_give"]), len(&p["to_approve"])), (0, 0));

    // Mom sees what she offers Ana, and what of it is to give, not the rest.
    let tax = json!({"kind": "challenge", "title": "Tax return", "user_id": ana.id,
        "reward": {"prize": "Weekend away"}});
    let id = offer(&app, &mom, tax).await;
    assert_eq!(
        page(&app, &mom, &mom).await["offered"][0]["title"],
        "Tax return"
    );
    progress(&app, &ana, &id, 1, 204).await;
    let p = page(&app, &mom, &mom).await;
    assert_eq!(len(&p["offered"]), 0);
    assert_eq!(p["to_give"][0]["prize"], "Weekend away");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_task_wins_its_reward_once(db: PgPool) {
    let app = test_app(db);
    let [mom, ana, leo] = home(&app).await;
    let l = list(&app, &mom, "House", "family").await;
    let add = format!("/todo/lists/{l}/tasks");
    let garage = json!({"tasks": [{"title": "Tidy the garage", "assignee_id": leo.id,
        "due_date": "2026-12-22", "repeat": {"every": 1, "unit": "week", "from": "due"},
        "reward": {"amount_minor": 500}}]});
    for p in [&ana, &leo] {
        ok(&app, p, 403, "POST", &add, garage.clone()).await;
    }
    let made = ok(&app, &mom, 201, "POST", &add, garage).await;
    let task = made[0]["id"].as_str().unwrap().to_string();
    let uri = format!("/todo/tasks/{task}");
    ok(
        &app,
        &leo,
        403,
        "PATCH",
        &uri,
        json!({"reward": {"amount_minor": 9000}}),
    )
    .await;
    // Sent back unchanged, with something else, it is no offer.
    let same = json!({"title": "Tidy up", "reward": {"amount_minor": 500}});
    ok(&app, &leo, 200, "PATCH", &uri, same).await;
    let sub =
        json!({"tasks": [{"title": "Bikes", "parent_id": task, "reward": {"amount_minor": 5}}]});
    ok(&app, &mom, 400, "POST", &add, sub).await;

    // Done: it waits. Undone: nothing waits. Done again and agreed: 5.00, once.
    let done = format!("{uri}/done");
    let on = |d: bool| json!({"done": d});
    ok(&app, &leo, 200, "PUT", &done, on(true)).await;
    assert_eq!(len(&page(&app, &mom, &leo).await["to_approve"]), 1);
    ok(&app, &leo, 200, "PUT", &done, on(false)).await;
    assert_eq!(len(&page(&app, &mom, &leo).await["to_approve"]), 0);
    ok(&app, &leo, 200, "PUT", &done, on(true)).await;
    let p = page(&app, &mom, &leo).await;
    let win = p["to_approve"][0]["id"].as_str().unwrap().to_string();
    let decide = format!("/rewards/wins/{win}?{DAY}");
    ok(&app, &mom, 204, "POST", &decide, json!({"approve": true})).await;
    ok(&app, &leo, 200, "PUT", &done, on(false)).await;
    ok(&app, &leo, 200, "PUT", &done, on(true)).await;
    let p = page(&app, &leo, &leo).await;
    assert_eq!(p["pocket"]["balance_minor"], 500);
    assert_eq!(len(&p["won"]), 1);
    // The next one, a week later, has the reward too.
    assert_eq!(p["to_win"][0]["amount_minor"], 500);
    assert_ne!(p["to_win"][0]["id"], json!(task));

    // Taken back, with its money.
    let back = format!("/rewards/wins/{win}");
    ok(&app, &leo, 403, "DELETE", &back, json!(null)).await;
    ok(&app, &mom, 204, "DELETE", &back, json!(null)).await;
    let p = page(&app, &leo, &leo).await;
    assert_eq!(p["pocket"]["balance_minor"], 0);
    assert_eq!(len(&p["won"]), 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_visitors_tick_waits_for_a_parent(db: PgPool) {
    let app = test_app(db);
    let [mom, _, leo] = home(&app).await;
    let l = list(&app, &mom, "House", "family").await;
    let tasks = json!({"tasks": [
        {"title": "Rake", "assignee_id": leo.id, "reward": {"amount_minor": 300}},
        {"title": "Sweep", "reward": {"amount_minor": 300}}]});
    let made = ok(
        &app,
        &mom,
        201,
        "POST",
        &format!("/todo/lists/{l}/tasks"),
        tasks,
    )
    .await;
    let link = json!({"list_id": l, "allow_edit": true, "include_details": true});
    let link = ok(&app, &mom, 201, "POST", "/todo-shares", link).await;
    let token = link["token"].as_str().unwrap();
    let shared = send(&app, "GET", &format!("/api/t/{token}/tasks"), None, None).await;
    assert_eq!(shared.status, 200, "{:?}", shared.json);
    assert!(!shared.json.to_string().contains("reward"));
    for t in made.as_array().unwrap() {
        let uri = format!("/api/t/{token}/tasks/{}/done", t["id"].as_str().unwrap());
        let r = send(&app, "PUT", &uri, None, Some(json!({"done": true}))).await;
        assert_eq!(r.status, 200, "{:?}", r.json);
    }
    let p = page(&app, &mom, &leo).await;
    assert_eq!(len(&p["to_approve"]), 1);
    assert_eq!(p["to_approve"][0]["title"], "Rake");
    assert_eq!(p["pocket"]["balance_minor"], 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_streak_is_won_every_time_it_is_reached(db: PgPool) {
    let app = test_app(db);
    let [mom, _, leo] = home(&app).await;
    let table = json!({"title": "Set the table", "assignee_id": leo.id, "repeats": "daily"});
    let table = chore(&app, &mom, table).await;
    let streak = json!({"kind": "streak", "chore_id": table, "target": 3,
        "reward": {"amount_minor": 300}});
    offer(&app, &mom, streak).await;
    // Days 22 to 24, the second one agreed to last.
    for day in [22, 23, 24] {
        tick(&app, &leo, &table, day).await;
    }
    let board = ok(
        &app,
        &mom,
        200,
        "GET",
        &format!("/chores?{DAY}"),
        json!(null),
    )
    .await;
    let ids: Vec<&str> = (board["pending"].as_array().unwrap().iter())
        .map(|p| p["completion_id"].as_str().unwrap())
        .collect();
    for (i, balance) in [(0, 0), (2, 0), (1, 300)] {
        let uri = format!("/chores/completions/{}?{DAY}", ids[i]);
        ok(&app, &mom, 204, "POST", &uri, json!({"approve": true})).await;
        let p = page(&app, &leo, &leo).await;
        assert_eq!(p["pocket"]["balance_minor"], balance);
    }
    // A parent who ticks his chore agrees to it at once.
    for (day, balance) in [(25, 300), (26, 300), (27, 600)] {
        tick(&app, &mom, &table, day).await;
        let p = page(&app, &leo, &leo).await;
        assert_eq!(p["pocket"]["balance_minor"], balance, "day {day}");
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_goal_of_the_family_is_won_by_everyone(db: PgPool) {
    let app = test_app(db);
    let [mom, ana, leo] = home(&app).await;
    let goal = json!({"kind": "family", "title": "2 chores", "target": 2,
        "reward": {"prize": "Pizza night"}});
    ok(&app, &ana, 403, "POST", "/rewards", goal.clone()).await;
    let counted = offer(&app, &mom, goal).await;
    for (who, title) in [(&mom, "Bins"), (&ana, "Dog")] {
        let c = chore(&app, &mom, json!({"title": title})).await;
        tick(&app, who, &c, 22).await;
    }
    for p in [&mom, &ana, &leo] {
        assert_eq!(page(&app, p, p).await["won"][0]["prize"], "Pizza night");
    }
    // Given once, for everyone.
    let p = page(&app, &mom, &mom).await;
    assert_eq!(len(&p["to_give"]), 1);
    let given = format!(
        "/rewards/wins/{}/given",
        p["to_give"][0]["id"].as_str().unwrap()
    );
    ok(&app, &mom, 204, "POST", &given, json!(null)).await;
    assert!(page(&app, &leo, &leo).await["won"][0]["given_at"].is_string());

    // One that counts nothing is reached when a parent says so, and only that one.
    let uri = format!("/rewards/{counted}/reached");
    ok(&app, &mom, 404, "POST", &uri, json!(null)).await;
    let calm = json!({"kind": "family", "title": "A calm month", "reward": {"amount_minor": 1000}});
    let uri = format!("/rewards/{}/reached", offer(&app, &mom, calm).await);
    ok(&app, &leo, 403, "POST", &uri, json!(null)).await;
    ok(&app, &mom, 204, "POST", &uri, json!(null)).await;
    assert_eq!(
        page(&app, &leo, &leo).await["pocket"]["balance_minor"],
        1000
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn turned_off_nothing_is_won(db: PgPool) {
    let app = test_app(db);
    let [mom, _, leo] = home(&app).await;
    let bins = json!({"title": "Bins", "assignee_id": leo.id, "reward_prize": "Ice cream"});
    let bins = chore(&app, &mom, bins).await;
    let apps = "/households/current/apps";
    ok(
        &app,
        &mom,
        200,
        "PUT",
        apps,
        json!({"enabled": ["chores", "todo"]}),
    )
    .await;
    assert_eq!(
        call(&app, &mom, "GET", "/rewards", json!(null))
            .await
            .status,
        404
    );
    assert_eq!(
        call(&app, &mom, "GET", "/pocket", json!(null)).await.status,
        404
    );
    tick(&app, &mom, &bins, 22).await;
    ok(
        &app,
        &mom,
        200,
        "PUT",
        apps,
        json!({"enabled": ["chores", "rewards"]}),
    )
    .await;
    let p = page(&app, &leo, &leo).await;
    assert_eq!((len(&p["won"]), len(&p["to_win"])), (0, 0));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn another_household_reaches_nothing(db: PgPool) {
    let app = test_app(db);
    let [mom, _, leo] = home(&app).await;
    let id = offer(
        &app,
        &mom,
        json!({"kind": "challenge", "title": "Swim 50 m",
        "reward": {"amount_minor": 500}}),
    )
    .await;
    progress(&app, &leo, &id, 1, 204).await;
    let win = page(&app, &mom, &leo).await["to_approve"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    // Mom's second household.
    let r = ok(
        &app,
        &mom,
        201,
        "POST",
        "/households",
        json!({"name": "Chalet"}),
    )
    .await;
    let other = r["id"]
        .as_str()
        .or(r["household"]["id"].as_str())
        .unwrap()
        .to_string();
    for (method, uri, body) in [
        ("PATCH", format!("/api/rewards/{id}"), json!({"title": "x"})),
        ("DELETE", format!("/api/rewards/{id}"), json!(null)),
        (
            "POST",
            format!("/api/rewards/wins/{win}"),
            json!({"approve": true}),
        ),
        (
            "GET",
            format!("/api/rewards?member={}", leo.id),
            json!(null),
        ),
    ] {
        let body = (!body.is_null()).then_some(body);
        let r = send_in(&app, method, &uri, &mom.token, &other, body).await;
        assert_eq!(r.status, 404, "{method} {uri}: {:?}", r.json);
    }
}

/// Pocket money from before the Rewards app keeps its balance, and its chores show as won.
#[sqlx::test(migrations = false)]
async fn pocket_money_of_before_is_kept(db: PgPool) {
    let migrations: Vec<_> = homy_db::MIGRATOR.iter().collect();
    for m in migrations.iter().filter(|m| m.version < 220) {
        sqlx::raw_sql(&m.sql).execute(&db).await.unwrap();
    }
    sqlx::raw_sql(
        "INSERT INTO households (id, name, disabled_apps) VALUES
             ('00000000-0000-0000-0000-000000000001', 'With', '{}'),
             ('00000000-0000-0000-0000-000000000002', 'Without', '{chores}');
         INSERT INTO users (id, email, name, password_hash) VALUES
             ('00000000-0000-0000-0000-000000000003', 'leo@example.com', 'Leo', 'x');
         INSERT INTO chores (id, household_id, title, reward_minor) VALUES
             ('00000000-0000-0000-0000-000000000004', '00000000-0000-0000-0000-000000000001', 'Dishes', 200);
         INSERT INTO chore_completions (id, chore_id, household_id, period, done_by, status) VALUES
             ('00000000-0000-0000-0000-000000000005', '00000000-0000-0000-0000-000000000004',
              '00000000-0000-0000-0000-000000000001', '2026-12-01',
              '00000000-0000-0000-0000-000000000003', 'approved');
         INSERT INTO pocket_entries (id, household_id, user_id, amount_minor, kind, note, on_date, completion_id)
         VALUES (gen_random_uuid(), '00000000-0000-0000-0000-000000000001',
                 '00000000-0000-0000-0000-000000000003', 200, 'reward', 'Dishes', '2026-12-01',
                 '00000000-0000-0000-0000-000000000005'),
                (gen_random_uuid(), '00000000-0000-0000-0000-000000000001',
                 '00000000-0000-0000-0000-000000000003', 500, 'gift', '', '2026-12-02', NULL);",
    )
    .execute(&db)
    .await
    .unwrap();
    for m in migrations.iter().filter(|m| m.version >= 220) {
        sqlx::raw_sql(&m.sql).execute(&db).await.unwrap();
    }
    let (sum, linked): (i64, i64) =
        sqlx::query_as("SELECT sum(amount_minor)::bigint, count(win_id) FROM pocket_entries")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!((sum, linked), (700, 1));
    let won: (String, i64, String, String) =
        sqlx::query_as("SELECT title, amount_minor, status, occurrence FROM reward_wins")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(
        won,
        ("Dishes".into(), 200, "won".into(), "2026-12-01".into())
    );
    let off: Vec<String> =
        sqlx::query_scalar("SELECT name FROM households WHERE 'rewards' = ANY (disabled_apps)")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(off, ["Without"]);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn allowances_are_paid_and_children_note_spending(db: PgPool) {
    let app = test_app(db);
    let (t, ana, leo, leo_id) = family(&app).await;
    let allowance = format!("/api/pocket/{leo_id}/allowance");
    let r = send(
        &app,
        "PUT",
        &allowance,
        Some(&leo),
        Some(json!({"amount_minor": 500, "every": "week"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "PUT",
        &format!("{allowance}?{DAY}"),
        Some(&t),
        Some(json!({"amount_minor": 500, "every": "week", "next_on": "2026-12-01"})),
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);

    // Four Tuesdays have come (1, 8, 15, 22 December): 4 × 5.00, paid once.
    for _ in 0..2 {
        let p = send(&app, "GET", &format!("/api/pocket?{DAY}"), Some(&t), None).await;
        assert_eq!(p.json[1]["balance_minor"], 2000, "{:?}", p.json);
        assert_eq!(p.json[1]["allowance"]["next_on"], "2026-12-29");
    }

    // Léo notes what he spent; he can't give himself money.
    let entries = format!("/api/pocket/{leo_id}/entries");
    let r = send(
        &app,
        "POST",
        &format!("{entries}?{DAY}"),
        Some(&leo),
        Some(json!({"amount_minor": 350, "kind": "spend", "note": "Comics"})),
    )
    .await;
    assert_eq!(r.status, 204);
    let r = send(
        &app,
        "POST",
        &entries,
        Some(&leo),
        Some(json!({"amount_minor": 10000, "kind": "gift"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "POST",
        &entries,
        Some(&t),
        Some(json!({"amount_minor": 1000, "kind": "gift", "note": "Birthday"})),
    )
    .await;
    assert_eq!(r.status, 204);

    let p = send(&app, "GET", &format!("/api/pocket?{DAY}"), Some(&leo), None).await;
    assert_eq!(p.json[0]["balance_minor"], 2000 - 350 + 1000);
    let e = send(&app, "GET", &entries, Some(&leo), None).await;
    let kinds: Vec<&str> = e
        .json
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds.iter().filter(|k| **k == "allowance").count(), 4);
    assert!(kinds.contains(&"spend") && kinds.contains(&"gift"));

    // Another adult can't read Léo's pocket.
    let r = send(&app, "GET", &entries, Some(&ana), None).await;
    assert_eq!(r.status, 404);

    // Stopped: nothing more is paid.
    send(&app, "DELETE", &allowance, Some(&t), None).await;
    let p = send(&app, "GET", "/api/pocket?today=2027-02-01", Some(&t), None).await;
    assert_eq!(p.json[1]["balance_minor"], 2650);
    assert!(p.json[1]["allowance"].is_null());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn who_did_the_chore_wins_it(db: PgPool) {
    let app = test_app(db);
    let [mom, ana, leo] = home(&app).await;
    let c =
        json!({"title": "Dishes", "repeats": "weekly", "assignee_id": leo.id, "reward_minor": 200});
    let c = chore(&app, &mom, c).await;
    tick(&app, &leo, &c, 22).await;
    // Someone else's from now on: what Léo did stays his.
    let uri = format!("/chores/{c}");
    let to = json!({"assignee_id": ana.id});
    ok(&app, &mom, 204, "PATCH", &uri, to).await;
    let board = ok(
        &app,
        &mom,
        200,
        "GET",
        &format!("/chores?{DAY}"),
        json!(null),
    )
    .await;
    let asked = board["pending"][0]["completion_id"].as_str().unwrap();
    let uri = format!("/chores/completions/{asked}?{DAY}");
    ok(&app, &mom, 204, "POST", &uri, json!({"approve": true})).await;
    let won = |p: Value| p["pocket"]["balance_minor"].clone();
    assert_eq!(won(page(&app, &mom, &leo).await), 200);
    assert_eq!(won(page(&app, &ana, &ana).await), 0);
}
