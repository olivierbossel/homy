//! Upgrades from earlier releases: each `homy-db/fixtures/releases/<version>.dump` (a database
//! made and seeded by that release) is restored, migrated by this server, and checked: no row
//! lost, members can still sign in and read their data. Before the first release there are no
//! fixtures, and the current schema is seeded and re-checked instead.
//!
//! Restoring fixtures needs `pg_restore` (PATH or `HOMY_PG_BIN`). The release workflow makes the
//! next fixture with `HOMY_FIXTURE_OUT=<file> cargo test -p homy-api --test it upgrades:: -- --ignored`.

use crate::common;
use common::*;
use homy_db::tools::{PgTools, Target};
use serde_json::json;
use sqlx::PgPool;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const PASSWORD: &str = "correct horse battery";

/// A household with a member and some data in each app, through the API.
async fn seed(app: &axum::Router) {
    let owner = owner(app).await;
    let enabled = json!([
        "money",
        "documents",
        "calendar",
        "contacts",
        "shopping",
        "photos",
        "chores"
    ]);
    let r = send(
        app,
        "PUT",
        "/api/households/current/apps",
        Some(&owner),
        Some(json!({ "enabled": enabled })),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(&owner),
        Some(json!({"role": "member"})),
    )
    .await;
    let r = register(app, "ana@example.com", inv.json["code"].as_str()).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let ana = r.json["token"].as_str().unwrap().to_string();

    let r = send(
        app,
        "POST",
        "/api/events",
        Some(&owner),
        Some(json!({
        "title": "Dentist", "starts_at": "2026-12-15T10:00:00Z", "ends_at": "2026-12-15T11:00:00Z",
        "space": "family"})),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    let r = send(
        app,
        "POST",
        "/api/contacts",
        Some(&ana),
        Some(json!({
        "name": "Dr Anne Favre", "phones": ["+41 21 555 00 00"]})),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    let r = send(
        app,
        "GET",
        "/api/shopping/lists?default_name=Courses",
        Some(&owner),
        None,
    )
    .await;
    let list = r.json[0]["id"].as_str().unwrap().to_string();
    let r = send(
        app,
        "POST",
        &format!("/api/shopping/lists/{list}/items"),
        Some(&ana),
        Some(json!({"text": "lait, pommes"})),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
}

/// Rows per table (except the migrations' own).
async fn counts(db: &PgPool) -> BTreeMap<String, i64> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT tablename::text FROM pg_tables WHERE schemaname = 'public' \
         AND tablename <> '_sqlx_migrations' ORDER BY 1",
    )
    .fetch_all(db)
    .await
    .unwrap();
    let mut out = BTreeMap::new();
    for t in tables {
        let n: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM \"{t}\""))
            .fetch_one(db)
            .await
            .unwrap();
        out.insert(t, n);
    }
    out
}

/// Both members sign in and read their household's data.
async fn readable(app: &axum::Router) {
    for email in ["owner@example.com", "ana@example.com"] {
        let r = send(
            app,
            "POST",
            "/api/auth/login",
            None,
            Some(json!({"email": email, "password": PASSWORD})),
        )
        .await;
        assert_eq!(r.status, 200, "{email}: {:?}", r.json);
        let t = r.json["token"].as_str().unwrap().to_string();
        for uri in [
            "/api/me",
            "/api/contacts",
            "/api/shopping/lists",
            "/api/events?from=2026-12-01&to=2026-12-31&tz=Europe/Zurich",
        ] {
            let r = send(app, "GET", uri, Some(&t), None).await;
            assert_eq!(r.status, 200, "{email} {uri}: {:?}", r.json);
        }
    }
}

fn no_row_lost(before: &BTreeMap<String, i64>, after: &BTreeMap<String, i64>) {
    for (table, n) in before {
        // A table may only disappear in a later release than the one that stopped using it,
        // with its data moved: report it so the change is deliberate.
        let m = after
            .get(table)
            .unwrap_or_else(|| panic!("table {table} was dropped"));
        assert!(m >= n, "{table}: {n} rows before the update, {m} after");
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_current_schema_keeps_its_data_across_an_update(db: PgPool) {
    let app = test_app(db.clone());
    seed(&app).await;
    let before = counts(&db).await;
    let o = homy_db::update::run(&db, &homy_db::MIGRATOR, None)
        .await
        .unwrap();
    assert!(o.applied.is_empty());
    assert_eq!(counts(&db).await, before);
    readable(&app).await;
}

fn fixtures() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../homy-db/fixtures/releases");
    let mut list: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "dump"))
        .collect();
    list.sort();
    list
}

fn target_of(db: &PgPool, name: &str) -> Target {
    let mut t = Target::from_url(&std::env::var("DATABASE_URL").unwrap()).unwrap();
    let o = db.connect_options();
    t.host = o.get_host().to_string();
    t.port = o.get_port();
    t.database = name.to_string();
    t
}

#[sqlx::test(migrations = false)]
async fn every_release_upgrades_to_this_one(db: PgPool) {
    let fixtures = fixtures();
    if fixtures.is_empty() {
        eprintln!("no release fixtures yet");
        return;
    }
    let tools = PgTools::locate(None);
    if tools.dump_major().await.is_err() {
        panic!("release fixtures need pg_restore (set HOMY_PG_BIN)");
    }
    for fixture in fixtures {
        let name = format!("homy_upgrade_{}", uuid::Uuid::now_v7().simple());
        sqlx::query(&format!("CREATE DATABASE {name}"))
            .execute(&db)
            .await
            .unwrap();
        let target = target_of(&db, &name);
        tools
            .restore(&target, &fixture)
            .await
            .unwrap_or_else(|e| panic!("{}: {e}", fixture.display()));
        let options = (*db.connect_options())
            .clone()
            .database(&name)
            .password(target.password.as_deref().unwrap_or_default());
        let pool = homy_db::connect_with(options).await.unwrap();
        let before = counts(&pool).await;
        homy_db::update::run(&pool, &homy_db::MIGRATOR, None)
            .await
            .unwrap_or_else(|e| panic!("{}: {e}", fixture.display()));
        no_row_lost(&before, &counts(&pool).await);
        readable(&test_app(pool.clone())).await;
        pool.close().await;
        sqlx::query(&format!("DROP DATABASE {name} WITH (FORCE)"))
            .execute(&db)
            .await
            .unwrap();
    }
}

/// Makes this release's fixture (run by the release workflow).
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
#[ignore]
async fn make_release_fixture(db: PgPool) {
    let out = PathBuf::from(std::env::var("HOMY_FIXTURE_OUT").expect("HOMY_FIXTURE_OUT"));
    seed(&test_app(db.clone())).await;
    let name = db.connect_options().get_database().unwrap().to_string();
    PgTools::locate(None)
        .dump(&target_of(&db, &name), &out)
        .await
        .unwrap();
    println!("wrote {}", out.display());
}

/// Photos preferences saved when the viewer's details were open by default: they follow the new
/// default, and nothing else changes.
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn saved_photo_details_follow_the_new_default(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    let uri = "/api/photos/preferences";
    let mine = send(&app, "GET", uri, Some(&mom), None).await;
    let mut p = mine.json["preferences"].clone();
    assert_eq!(p["details"], false, "{:?}", mine.json);
    p["details"] = json!(true);
    p["grid"] = json!("large");
    let r = send(&app, "PUT", uri, Some(&mom), Some(p)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    sqlx::raw_sql(include_str!(
        "../../../homy-db/migrations/0180_photo_details_closed.sql"
    ))
    .execute(&db)
    .await
    .unwrap();
    let r = send(&app, "GET", uri, Some(&mom), None).await;
    assert_eq!(r.json["preferences"]["details"], false);
    assert_eq!(r.json["preferences"]["grid"], "large");
}
