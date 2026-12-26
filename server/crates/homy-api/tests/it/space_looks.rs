//! The color and icon of each space: defaults, who may change them, and what everyone sees.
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
async fn every_space_starts_with_its_own_look(db: PgPool) {
    let app = test_app(db);
    let [mom, admin, lea, dad] = household(&app).await;
    let family = of_kind(&app, &mom, "family").await;
    assert_eq!(
        (&family["color"], &family["icon"]),
        (&json!("blue"), &json!("users"))
    );
    let mut colors = HashSet::from(["blue".to_string()]);
    for m in [&mom, &admin, &lea, &dad] {
        let own = of_kind(&app, m, "personal").await;
        assert_eq!(own["icon"], "lock");
        assert!(
            colors.insert(own["color"].as_str().unwrap().into()),
            "{own}"
        );
    }
    // A shared space takes a free color too, whichever way it is made.
    let r = send(
        &app,
        "POST",
        "/api/spaces/for",
        Some(&mom.token),
        Some(json!({"members": [lea.id]})),
    )
    .await;
    assert_eq!(r.json["icon"], "group");
    assert!(colors.insert(r.json["color"].as_str().unwrap().into()));
    // Or the look it is given.
    let new = |look: Value| {
        let mut body = json!({"name": "Trip", "members": [{"user_id": dad.id}]});
        body.as_object_mut()
            .unwrap()
            .extend(look.as_object().unwrap().clone());
        body
    };
    let url = "/api/spaces";
    let r = send(
        &app,
        "POST",
        url,
        Some(&mom.token),
        Some(new(json!({"color": "red", "icon": "plane"}))),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(
        (&r.json["color"], &r.json["icon"]),
        (&json!("red"), &json!("plane"))
    );
    let r = send(
        &app,
        "POST",
        url,
        Some(&mom.token),
        Some(new(json!({"color": "beige"}))),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    // More spaces than colors: they are reused.
    for _ in 0..8 {
        let r = send(&app, "POST", url, Some(&mom.token), Some(new(json!({})))).await;
        assert_eq!(r.status, 201, "{:?}", r.json);
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn who_chooses_a_look_and_who_sees_it(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let [mom, admin, lea, dad] = household(&app).await;
    let look = || json!({"color": "pink", "icon": "heart"});

    // Family: the owner and admins, and everyone sees it.
    let family = of_kind(&app, &lea, "family").await;
    assert_eq!(patch(&app, &lea, &family, look()).await.status, 403);
    assert_eq!(patch(&app, &admin, &family, look()).await.status, 200);
    let r = patch(&app, &mom, &family, json!({"icon": "home"})).await;
    assert_eq!(
        (&r.json["color"], &r.json["icon"]),
        (&json!("pink"), &json!("home"))
    );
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
    assert_eq!(
        (&seen["color"], &seen["icon"]),
        (&json!("pink"), &json!("heart"))
    );

    // A client that only knows names renames, and the look stays.
    let r = patch(&app, &mom, &parents, json!({"name": "Mom & Dad"})).await;
    assert_eq!(r.json["name"], "Mom & Dad");
    assert_eq!(r.json["color"], "pink");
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
        .find(|f| f["path"] == "shared")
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
async fn migration_gives_existing_spaces_different_looks(db: PgPool) {
    let migrations: Vec<_> = homy_db::MIGRATOR.iter().collect();
    for m in migrations.iter().filter(|m| m.version < 150) {
        sqlx::raw_sql(&m.sql).execute(&db).await.unwrap();
    }
    let h = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO households (id, name) VALUES ($1, 'Home')")
        .bind(h)
        .execute(&db)
        .await
        .unwrap();
    for n in 0..3 {
        sqlx::query("INSERT INTO spaces (household_id, kind, name) VALUES ($1, 'shared', $2)")
            .bind(h)
            .bind(format!("Space {n}"))
            .execute(&db)
            .await
            .unwrap();
    }
    for m in migrations.iter().filter(|m| m.version >= 150) {
        sqlx::raw_sql(&m.sql).execute(&db).await.unwrap();
    }
    let rows: Vec<(String, String, String)> =
        sqlx::query_as("SELECT kind, color, icon FROM spaces ORDER BY kind, name")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(rows[0], ("family".into(), "blue".into(), "users".into()));
    let colors: HashSet<_> = rows.iter().map(|r| &r.1).collect();
    assert_eq!(colors.len(), 4, "{rows:?}");
}
