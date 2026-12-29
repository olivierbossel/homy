use crate::common;
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// The owner and an adult member; their tokens.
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

fn names(r: &Value) -> Vec<String> {
    r.as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect()
}

fn titles(r: &Value) -> Vec<String> {
    r.as_array()
        .unwrap()
        .iter()
        .filter(|o| o["kind"] == "event")
        .map(|o| o["title"].as_str().unwrap().to_string())
        .collect()
}

async fn event(app: &Router, t: &str, body: Value) -> Value {
    let r = send(app, "POST", "/api/events", Some(t), Some(body)).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json
}

const RANGE: &str = "/api/events?from=2026-12-01&to=2026-12-31&tz=Europe/Zurich";

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn calendars_per_space_and_who_manages_them(db: PgPool) {
    let app = test_app(db);
    let (t, ana) = pair(&app).await;

    // Each member sees the Family default and their own default.
    let r = send(&app, "GET", "/api/calendars", Some(&t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(names(&r.json), ["Family", "Personal"]);
    let family = r.json[0]["id"].as_str().unwrap().to_string();
    assert_eq!(r.json[0]["is_default"], true);
    assert_eq!(r.json[0]["agent_access"], "write");
    // Family's default calendar and address book are blue, a member's own violet.
    let spaces = send(&app, "GET", "/api/spaces", Some(&t), None).await.json;
    let books = send(&app, "GET", "/api/contact-books", Some(&t), None).await;
    assert_eq!(books.status, 200, "{:?}", books.json);
    for item in [&r.json, &books.json]
        .iter()
        .flat_map(|l| l.as_array().unwrap())
    {
        let space = spaces.as_array().unwrap().iter();
        let space = space.clone().find(|s| s["id"] == item["space_id"]).unwrap();
        let color = if space["kind"] == "family" {
            "blue"
        } else {
            "violet"
        };
        assert_eq!(item["color"], color, "{}", item["name"]);
    }

    // A member adds their own calendar, but not a Family one.
    let r = send(
        &app,
        "POST",
        "/api/calendars",
        Some(&ana),
        Some(json!({"name": "Sport", "color": "teal", "space": "mine"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["agent_access"], "write");
    let sport = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        "/api/calendars",
        Some(&ana),
        Some(json!({"name": "School", "space": "family"})),
    )
    .await;
    assert_eq!(r.status, 403, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/calendars",
        Some(&ana),
        Some(json!({"name": "X", "color": "chartreuse", "space": "mine"})),
    )
    .await;
    assert_eq!(r.status, 400);

    // Nor can they change, move into Family or delete a Family calendar.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/calendars/{family}"),
        Some(&ana),
        Some(json!({"agent_access": "none"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "PATCH",
        &format!("/api/calendars/{sport}"),
        Some(&ana),
        Some(json!({"space": "family"})),
    )
    .await;
    assert_eq!(r.status, 403);

    // The owner adds a Family calendar; everyone sees it and adds events to it.
    let r = send(
        &app,
        "POST",
        "/api/calendars",
        Some(&t),
        Some(json!({"name": "School", "color": "amber", "space": "family"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let school = r.json["id"].as_str().unwrap().to_string();
    let r = send(&app, "GET", "/api/calendars", Some(&ana), None).await;
    assert_eq!(names(&r.json), ["Family", "School", "Personal", "Sport"]);
    let ev = event(
        &app,
        &ana,
        json!({"title": "Parents' evening", "calendar_id": school,
        "starts_at": "2026-12-10T18:00:00Z"}),
    )
    .await;
    assert_eq!(ev["calendar_id"], school.as_str());
    assert!(owner_of(&app, &ana, &ev).await.is_null());

    // A private calendar stays private: its event is invisible to the owner.
    let ev = event(
        &app,
        &ana,
        json!({"title": "Climbing", "calendar_id": sport,
        "starts_at": "2026-12-11T18:00:00Z"}),
    )
    .await;
    assert!(owner_of(&app, &ana, &ev).await.is_string());
    let r = send(
        &app,
        "GET",
        &format!("/api/events/{}", ev["id"].as_str().unwrap()),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    let r = send(
        &app,
        "PATCH",
        &format!("/api/calendars/{sport}"),
        Some(&t),
        Some(json!({"name": "Mine now"})),
    )
    .await;
    assert_eq!(r.status, 404);
    let r = send(&app, "GET", RANGE, Some(&t), None).await;
    assert_eq!(titles(&r.json), ["Parents' evening"]);
    let r = send(&app, "GET", RANGE, Some(&ana), None).await;
    assert_eq!(titles(&r.json), ["Parents' evening", "Climbing"]);
    assert_eq!(r.json[0]["color"], "amber");

    // `space` still works: it means that space's default calendar.
    let ev = event(
        &app,
        &ana,
        json!({"title": "Dentist", "space": "mine",
        "starts_at": "2026-12-12T09:00:00Z"}),
    )
    .await;
    let r = send(&app, "GET", "/api/calendars", Some(&ana), None).await;
    let personal = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Personal")
        .unwrap()["id"]
        .clone();
    assert_eq!(ev["calendar_id"], personal);
    // Moving it to a Family calendar shares it.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/events/{}", ev["id"].as_str().unwrap()),
        Some(&ana),
        Some(json!({"calendar_id": family})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert!(owner_of(&app, &ana, &r.json).await.is_null());

    // Hiding is per member.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/calendars/{school}"),
        Some(&ana),
        Some(json!({"hidden": true})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["hidden"], true);
    let r = send(&app, "GET", RANGE, Some(&ana), None).await;
    assert_eq!(titles(&r.json), ["Climbing", "Dentist"]);
    let r = send(&app, "GET", RANGE, Some(&t), None).await;
    assert_eq!(titles(&r.json), ["Parents' evening", "Dentist"]);
    // `calendars=` narrows the range.
    let r = send(
        &app,
        "GET",
        &format!("{RANGE}&calendars={family}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(titles(&r.json), ["Dentist"]);

    // Defaults can't be deleted; others take their events with them.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/calendars/{family}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 400);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/calendars/{school}"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/calendars/{school}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let r = send(&app, "GET", RANGE, Some(&t), None).await;
    assert_eq!(titles(&r.json), ["Dentist"]);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/calendars/{sport}"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
}

async fn rpc(app: &Router, token: &str, id: u32, name: &str, args: Value) -> Value {
    let r = send(
        app,
        "POST",
        "/mcp?tz=Europe/Zurich",
        Some(token),
        Some(json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": name, "arguments": args}
        })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["result"].clone()
}

fn text(r: &Value) -> String {
    r["content"][0]["text"].as_str().unwrap().to_string()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn agents_follow_each_calendars_access(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let tok = send(
        &app,
        "POST",
        "/api/tokens",
        Some(&t),
        Some(json!({"name": "agent"})),
    )
    .await;
    let agent = tok.json["secret"].as_str().unwrap().to_string();

    let mk = |name: &'static str, access: &'static str| {
        let (app, t) = (app.clone(), t.clone());
        async move {
            let r = send(
                &app,
                "POST",
                "/api/calendars",
                Some(&t),
                Some(json!({"name": name, "agent_access": access})),
            )
            .await;
            assert_eq!(r.status, 201, "{:?}", r.json);
            r.json["id"].as_str().unwrap().to_string()
        }
    };
    let secret = mk("Surprises", "none").await;
    let school = mk("School", "read").await;
    let sport = mk("Sport", "write").await;
    for (cal, title) in [(&secret, "Party"), (&school, "Exam"), (&sport, "Match")] {
        event(
            &app,
            &t,
            json!({"title": title, "calendar_id": cal,
            "starts_at": "2026-12-10T10:00:00Z"}),
        )
        .await;
    }

    let r = rpc(&app, &agent, 1, "calendars", json!({})).await;
    let listed = text(&r);
    assert!(
        listed.contains("School") && listed.contains("Sport") && !listed.contains("Surprises"),
        "{listed}"
    );

    let r = rpc(
        &app,
        &agent,
        2,
        "calendar",
        json!({"from": "2026-12-10", "to": "2026-12-10"}),
    )
    .await;
    let items = text(&r);
    assert!(
        items.contains("Exam") && items.contains("Match") && !items.contains("Party"),
        "{items}"
    );

    // Writes need write access.
    let r = rpc(
        &app,
        &agent,
        3,
        "add_event",
        json!({"title": "Revision", "date": "2026-12-11", "calendar": "school"}),
    )
    .await;
    assert_eq!(r["isError"], true, "{r:?}");
    let r = rpc(
        &app,
        &agent,
        4,
        "add_event",
        json!({"title": "Hidden", "date": "2026-12-11", "calendar": secret}),
    )
    .await;
    assert_eq!(r["isError"], true, "{r:?}");
    let r = rpc(&app, &agent, 5, "add_event",
        json!({"title": "Training", "date": "2026-12-11", "start_time": "18:00", "calendar": "Sport"})).await;
    assert_eq!(r["isError"], false, "{r:?}");
    let created: Value = serde_json::from_str(&text(&r)).unwrap();
    let id = created["created"]["id"].as_str().unwrap().to_string();
    assert_eq!(created["created"]["calendar"], "Sport");

    // Change it: a new start keeps its length.
    let r = rpc(
        &app,
        &agent,
        6,
        "update_event",
        json!({"id": id, "start_time": "19:00", "title": "Training (late)"}),
    )
    .await;
    assert_eq!(r["isError"], false, "{r:?}");
    let ev = send(&app, "GET", &format!("/api/events/{id}"), Some(&t), None).await;
    assert_eq!(ev.json["title"], "Training (late)");
    assert_eq!(ev.json["starts_at"], "2026-12-11T18:00:00Z");
    assert_eq!(ev.json["ends_at"], "2026-12-11T19:00:00Z");
    // It can't move into a read-only calendar.
    let r = rpc(
        &app,
        &agent,
        7,
        "update_event",
        json!({"id": id, "calendar": "School"}),
    )
    .await;
    assert_eq!(r["isError"], true, "{r:?}");

    // Events of read-only and closed calendars can't be changed or deleted.
    let r = send(&app, "GET", RANGE, Some(&t), None).await;
    let exam = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["title"] == "Exam")
        .unwrap()["ref_id"]
        .clone();
    let party = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["title"] == "Party")
        .unwrap()["ref_id"]
        .clone();
    for ev in [&exam, &party] {
        let r = rpc(&app, &agent, 8, "delete_event", json!({"id": ev})).await;
        assert_eq!(r["isError"], true, "{r:?}");
    }
    let r = rpc(&app, &agent, 9, "delete_event", json!({"id": id})).await;
    assert_eq!(r["isError"], false, "{r:?}");

    // Closing the calendar to agents hides it at once.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/calendars/{sport}"),
        Some(&t),
        Some(json!({"agent_access": "none"})),
    )
    .await;
    assert_eq!(r.status, 200);
    let r = rpc(
        &app,
        &agent,
        10,
        "calendar",
        json!({"from": "2026-12-10", "to": "2026-12-10"}),
    )
    .await;
    assert!(!text(&r).contains("Match"));
}

#[sqlx::test(migrations = false)]
async fn migration_puts_events_in_default_calendars(db: PgPool) {
    let migrations: Vec<_> = homy_db::MIGRATOR.iter().collect();
    for m in migrations.iter().filter(|m| m.version < 50) {
        sqlx::raw_sql(&m.sql).execute(&db).await.unwrap();
    }
    let (h, ana) = (uuid::Uuid::now_v7(), uuid::Uuid::now_v7());
    sqlx::query("INSERT INTO households (id, name) VALUES ($1, 'Home')")
        .bind(h)
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO users (id, email, name, password_hash) VALUES ($1, 'a@x', 'Ana', '')")
        .bind(ana)
        .execute(&db)
        .await
        .unwrap();
    for (title, owner) in [("Shared", None), ("Private", Some(ana))] {
        sqlx::query(
            "INSERT INTO events (id, household_id, uid, title, starts_at, ends_at, owner_id)
                     VALUES ($1, $2, $3, $4, now(), now(), $5)",
        )
        .bind(uuid::Uuid::now_v7())
        .bind(h)
        .bind(title)
        .bind(title)
        .bind(owner)
        .execute(&db)
        .await
        .unwrap();
    }
    for m in migrations.iter().filter(|m| m.version >= 50) {
        sqlx::raw_sql(&m.sql).execute(&db).await.unwrap();
    }
    let rows: Vec<(String, String, bool, String)> = sqlx::query_as(
        "SELECT e.title, c.name, c.space_id = e.space_id, c.agent_access
         FROM events e JOIN calendars c ON c.id = e.calendar_id ORDER BY e.title",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(
        rows,
        [
            ("Private".into(), "Personal".into(), true, "write".into()),
            ("Shared".into(), "Family".into(), true, "write".into()),
        ]
    );
}

#[sqlx::test(migrations = false)]
async fn migration_gives_default_calendars_their_spaces_color(db: PgPool) {
    let migrations: Vec<_> = homy_db::MIGRATOR.iter().collect();
    for m in migrations.iter().filter(|m| m.version < 175) {
        sqlx::raw_sql(&m.sql).execute(&db).await.unwrap();
    }
    // A space of each kind per household: one household's calendars are violet, the other's green.
    for (home, color) in [("Violet", "violet"), ("Green", "green")] {
        let h = uuid::Uuid::now_v7();
        sqlx::query("INSERT INTO households (id, name) VALUES ($1, $2)")
            .bind(h)
            .bind(home)
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("DELETE FROM calendars WHERE household_id = $1")
            .bind(h)
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("UPDATE spaces SET color = 'blue' WHERE household_id = $1 AND kind = 'family'")
            .bind(h)
            .execute(&db)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO spaces (household_id, kind, name, color) VALUES ($1, 'shared', 'Us', 'pink')",
        )
        .bind(h)
        .execute(&db)
        .await
        .unwrap();
        // The default of each space, and another calendar that stays as it is.
        sqlx::query(
            "INSERT INTO calendars (id, household_id, space_id, name, color, is_default)
             SELECT gen_random_uuid(), $1, s.id, s.kind || CASE WHEN d THEN '' ELSE '-other' END, $2, d
             FROM spaces s, (VALUES (true), (false)) v(d) WHERE s.household_id = $1",
        )
        .bind(h)
        .bind(color)
        .execute(&db)
        .await
        .unwrap();
    }
    for m in migrations.iter().filter(|m| m.version >= 175) {
        sqlx::raw_sql(&m.sql).execute(&db).await.unwrap();
    }
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT h.name, c.name, c.color FROM calendars c JOIN households h ON h.id = c.household_id
         ORDER BY 1, 2",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    let rows: Vec<_> = rows
        .iter()
        .map(|(h, c, color)| (h.as_str(), c.as_str(), color.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("Green", "family", "green"),
            ("Green", "family-other", "green"),
            ("Green", "shared", "green"),
            ("Green", "shared-other", "green"),
            ("Violet", "family", "blue"),
            ("Violet", "family-other", "violet"),
            ("Violet", "shared", "pink"),
            ("Violet", "shared-other", "violet"),
        ]
    );
}
