//! The icon of each space: defaults, who may change them, and what everyone sees.
use crate::common;
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashSet;

struct Member {
    token: String,
    id: String,
}

/// The owner, an admin and two plain members.
async fn household(app: &Router) -> [Member; 4] {
    let token = owner(app).await;
    let me = send(app, "GET", "/api/me", Some(&token), None).await;
    let mut out = vec![Member {
        id: me.json["user"]["id"].as_str().unwrap().into(),
        token: token.clone(),
    }];
    for (email, role) in [
        ("admin@example.com", "admin"),
        ("lea@example.com", "member"),
        ("dad@example.com", "member"),
    ] {
        let inv = send(
            app,
            "POST",
            "/api/households/current/invites",
            Some(&token),
            Some(json!({"role": role})),
        )
        .await;
        let r = register(app, email, inv.json["code"].as_str()).await;
        assert_eq!(r.status, 201, "{:?}", r.json);
        out.push(Member {
            token: r.json["token"].as_str().unwrap().into(),
            id: r.json["user"]["id"].as_str().unwrap().into(),
        });
    }
    out.try_into().ok().unwrap()
}

async fn spaces(app: &Router, m: &Member) -> Vec<Value> {
    let r = send(app, "GET", "/api/spaces", Some(&m.token), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json.as_array().unwrap().clone()
}

async fn of_kind(app: &Router, m: &Member, kind: &str) -> Value {
    let all = spaces(app, m).await;
    all.into_iter().find(|s| s["kind"] == kind).unwrap()
}

async fn patch(app: &Router, m: &Member, space: &Value, body: Value) -> TestResponse {
    let url = format!("/api/spaces/{}", space["id"].as_str().unwrap());
    send(app, "PATCH", &url, Some(&m.token), Some(body)).await
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn every_space_starts_with_its_own_icon(db: PgPool) {
    let app = test_app(db);
    let [mom, admin, lea, dad] = household(&app).await;
    let family = of_kind(&app, &mom, "family").await;
    assert_eq!(family["icon"], "users");
    assert!(family.get("color").is_none());
    let mut icons = HashSet::from(["users".to_string()]);
    for m in [&mom, &admin, &lea, &dad] {
        let own = of_kind(&app, m, "personal").await;
        assert!(icons.insert(own["icon"].as_str().unwrap().into()), "{own}");
    }
    // A shared space takes a free icon too, whichever way it is made.
    let body = json!({"members": [lea.id]});
    let r = send(
        &app,
        "POST",
        "/api/spaces/for",
        Some(&mom.token),
        Some(body),
    )
    .await;
    assert!(icons.insert(r.json["icon"].as_str().unwrap().into()));
    assert!(
        !icons.contains("group") && !icons.contains("lock"),
        "{icons:?}"
    );
    // Its default calendar has a color neither Family's nor her own has.
    let event = json!({"title": "Trip", "space": r.json["id"], "starts_at": "2026-12-01T10:00:00Z",
        "ends_at": "2026-12-01T11:00:00Z", "tz": "UTC"});
    let e = send(&app, "POST", "/api/events", Some(&mom.token), Some(event)).await;
    assert_eq!(e.status, 201, "{:?}", e.json);
    let cals = send(&app, "GET", "/api/calendars", Some(&mom.token), None).await;
    let cals = cals.json.as_array().unwrap().clone();
    let shared = cals
        .iter()
        .find(|c| c["id"] == e.json["calendar_id"])
        .unwrap();
    assert_eq!(shared["color"], "teal");

    // Or the icon it is given; a color, from an older app, is ignored.
    let new = |look: Value| {
        let mut body = json!({"name": "Trip", "members": [{"user_id": dad.id}]});
        body.as_object_mut()
            .unwrap()
            .extend(look.as_object().unwrap().clone());
        body
    };
    for (look, status, icon) in [
        (json!({"color": "red", "icon": "plane"}), 201, "plane"),
        (json!({"icon": "group"}), 201, "group"),
        (json!({"icon": "skull"}), 400, ""),
    ] {
        let r = send(
            &app,
            "POST",
            "/api/spaces",
            Some(&mom.token),
            Some(new(look)),
        )
        .await;
        assert_eq!(r.status, status, "{:?}", r.json);
        if status == 201 {
            assert_eq!(r.json["icon"], icon);
        }
    }
    // More spaces than icons: they are reused.
    for _ in 0..8 {
        let body = Some(new(json!({})));
        let r = send(&app, "POST", "/api/spaces", Some(&mom.token), body).await;
        assert_eq!(r.status, 201, "{:?}", r.json);
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn who_chooses_an_icon_and_who_sees_it(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let [mom, admin, lea, dad] = household(&app).await;
    let look = || json!({"icon": "heart"});

    // Family: the owner and admins, and everyone sees it.
    let family = of_kind(&app, &lea, "family").await;
    assert_eq!(patch(&app, &lea, &family, look()).await.status, 403);
    assert_eq!(patch(&app, &admin, &family, look()).await.status, 200);
    let r = patch(&app, &mom, &family, json!({"icon": "home"})).await;
    assert_eq!(r.json["icon"], "home");
    assert_eq!(of_kind(&app, &dad, "family").await["icon"], "home");
    // It has no name to change.
    assert_eq!(
        patch(&app, &mom, &family, json!({"name": "Us"}))
            .await
            .status,
        400
    );

    // My own space: only me.
    let own = of_kind(&app, &lea, "personal").await;
    assert_eq!(patch(&app, &lea, &own, look()).await.status, 200);
    assert_eq!(patch(&app, &mom, &own, look()).await.status, 404);

    // A shared space: its editors; a read-only member and someone outside can't.
    let r = send(
        &app,
        "POST",
        "/api/spaces",
        Some(&mom.token),
        Some(json!({"name": "Parents", "members": [
            {"user_id": dad.id}, {"user_id": lea.id, "role": "read"}]})),
    )
    .await;
    let parents = r.json;
    assert_eq!(patch(&app, &dad, &parents, look()).await.status, 200);
    assert_eq!(patch(&app, &lea, &parents, look()).await.status, 403);
    assert_eq!(patch(&app, &admin, &parents, look()).await.status, 404);
    let seen = spaces(&app, &lea).await;
    let seen = seen.iter().find(|s| s["id"] == parents["id"]).unwrap();
    assert_eq!(seen["icon"], "heart");
    // An older app that sends a color changes nothing.
    let r = patch(&app, &mom, &parents, json!({"color": "pink"})).await;
    assert_eq!((r.status, &r.json["icon"]), (200, &json!("heart")));

    // A client that only knows names renames, and the icon stays.
    let r = patch(&app, &mom, &parents, json!({"name": "Mom & Dad"})).await;
    assert_eq!(r.json["name"], "Mom & Dad");
    assert_eq!(r.json["icon"], "heart");
    // A change that is refused changes nothing.
    let r = patch(&app, &mom, &parents, json!({"name": "X", "icon": "skull"})).await;
    assert_eq!(r.status, 400);
    let still = spaces(&app, &mom).await;
    let still = still.iter().find(|s| s["id"] == parents["id"]).unwrap();
    assert_eq!(still["name"], "Mom & Dad");

    // Another household can't reach it.
    let r = register(&app, "stranger@example.com", None).await;
    let stranger = Member {
        token: r.json["token"].as_str().unwrap().into(),
        id: String::new(),
    };
    for s in [&family, &own, &parents] {
        assert_eq!(patch(&app, &stranger, s, look()).await.status, 404);
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_folder_says_its_space(db: PgPool) {
    let app = test_app(db);
    let token = owner(&app).await;
    let family = family_space(&app, &token).await;
    let r = send(&app, "GET", "/api/files/tree", Some(&token), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["space_id"], Value::Null);
    let shared = r.json["folders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == "shared/Files")
        .unwrap();
    assert_eq!(shared["space_id"], family);
    let r = send(
        &app,
        "GET",
        "/api/files/tree?path=shared/Files",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(r.json["space_id"], family, "{:?}", r.json);
}

#[sqlx::test(migrations = false)]
async fn migration_gives_spaces_on_an_old_default_a_free_icon(db: PgPool) {
    let migrations: Vec<_> = homy_db::MIGRATOR.iter().collect();
    for m in migrations.iter().filter(|m| m.version < 176) {
        sqlx::raw_sql(&m.sql).execute(&db).await.unwrap();
    }
    let h = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO households (id, name) VALUES ($1, 'Home')")
        .bind(h)
        .execute(&db)
        .await
        .unwrap();
    // Two on the old default, and two whose icon someone chose, one of them the first free one.
    for (name, icon) in [
        ("A", None),
        ("B", None),
        ("C", Some("heart")),
        ("D", Some("paw")),
    ] {
        sqlx::query(
            "INSERT INTO spaces (household_id, kind, name, icon) VALUES ($1, 'shared', $2, $3)",
        )
        .bind(h)
        .bind(name)
        .bind(icon)
        .execute(&db)
        .await
        .unwrap();
    }
    for m in migrations.iter().filter(|m| m.version >= 176) {
        sqlx::raw_sql(&m.sql).execute(&db).await.unwrap();
    }
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT coalesce(name, kind), icon FROM spaces ORDER BY kind, icon")
            .fetch_all(&db)
            .await
            .unwrap();
    let icon = |name: &str| rows.iter().find(|r| r.0 == name).unwrap().1.as_str();
    assert_eq!(
        (icon("family"), icon("C"), icon("D")),
        ("users", "heart", "paw")
    );
    assert_eq!(
        HashSet::from([icon("A"), icon("B")]),
        HashSet::from(["star", "home"])
    );
}
