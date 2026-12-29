//! What a member shares in Homy: every kind of item, who sees which, and what can be changed.
use crate::common;
use crate::files_ops::put;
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

async fn shared(app: &Router, token: &str, query: &str) -> Value {
    ok(
        app,
        "GET",
        &format!("/api/spaces/shared{query}"),
        token,
        None,
    )
    .await
}

fn names(v: &Value) -> Vec<String> {
    let mut all: Vec<String> = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            format!(
                "{}:{}",
                i["kind"].as_str().unwrap(),
                i["name"].as_str().unwrap()
            )
        })
        .collect();
    all.sort();
    all
}

fn one<'a>(v: &'a Value, name: &str) -> &'a Value {
    let mut items = v["items"].as_array().unwrap().iter();
    items
        .find(|i| i["name"] == name)
        .unwrap_or_else(|| panic!("{name}: {v}"))
}

async fn list(app: &Router, token: &str, name: &str, space: &str) -> String {
    let body = json!({"name": name, "space": space});
    let l = ok(app, "POST", "/api/shopping/lists", token, Some(body)).await;
    l["id"].as_str().unwrap().to_string()
}

/// Every kind is listed once it is in Family, and no more once it is the member's alone. The rows are
/// written as they are, so that a kind added to the registry fails here until it is one of them.
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn every_kind_is_listed(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    let me = ok(&app, "GET", "/api/me", &mom, None).await;
    let family = family_space(&app, &mom).await;
    let spaces = ok(&app, "GET", "/api/spaces", &mom, None).await;
    let mine = spaces.as_array().unwrap().iter();
    let mine = mine.clone().find(|s| s["kind"] == "personal").unwrap()["id"].clone();
    let household = me["households"][0]["id"].as_str().unwrap();
    let user = me["user"]["id"].as_str().unwrap();

    ok(&app, "GET", "/api/calendars", &mom, None).await;
    ok(&app, "GET", "/api/contact-books", &mom, None).await;
    let file = |n: u8| format!("00000000-0000-0000-0000-0000000000{n:02}");
    for n in 1..=4 {
        sqlx::query(
            "INSERT INTO files (id, household_id, space_id, sha256, filename, mime, size_bytes, storage_key)
             VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5, 'image/jpeg', 1, $4)",
        )
        .bind(file(n))
        .bind(household)
        .bind(family.as_str())
        .bind(format!("k{n}"))
        .bind(format!("file {n}"))
        .execute(&db)
        .await
        .unwrap();
    }
    let cal = "(SELECT id FROM calendars WHERE space_id = $3::uuid AND is_default)";
    let book = "(SELECT id FROM address_books WHERE space_id = $3::uuid AND is_default)";
    let (f1, f2, f3, f4) = (file(1), file(2), file(3), file(4));
    let rows = [
        (
            "folder",
            "folders",
            "name".to_string(),
            "'Folder'".to_string(),
        ),
        (
            "document",
            "documents",
            "title, file_id".into(),
            format!("'Document', '{f1}'"),
        ),
        ("photo", "photos", "file_id".into(), format!("'{f2}'")),
        ("album", "albums", "name".into(), "'Album'".into()),
        (
            "shopping_list",
            "shopping_lists",
            "name".into(),
            "'List'".into(),
        ),
        ("todo_list", "todo_lists", "name".into(), "'Todo'".into()),
        ("calendar", "calendars", "name".into(), "'Calendar'".into()),
        (
            "event",
            "events",
            "uid, title, starts_at, ends_at, calendar_id, dav_name".into(),
            format!("'u', 'Event', now(), now(), {cal}, 'e.ics'"),
        ),
        (
            "address_book",
            "address_books",
            "name".into(),
            "'Book'".into(),
        ),
        (
            "contact",
            "contacts",
            "uid, name, address_book_id, dav_name".into(),
            format!("'u', 'Contact', {book}, 'c.vcf'"),
        ),
        (
            "account",
            "accounts",
            "name, currency".into(),
            "'Account', 'CHF'".into(),
        ),
        (
            "goal",
            "money_goals",
            "name, currency, target_minor".into(),
            "'Goal', 'CHF', 100".into(),
        ),
        (
            "invoice",
            "invoices",
            "payee, amount_minor, currency".into(),
            "'Bill', 1, 'CHF'".into(),
        ),
        (
            "subscription",
            "subscriptions",
            "name, amount_minor, currency, interval, anchor_date".into(),
            "'Subscription', 1, 'CHF', 'month', now()".into(),
        ),
        (
            "inbox_item",
            "inbox_items",
            "file_id".into(),
            format!("'{f3}'"),
        ),
        (
            "files_folder",
            "drive_folders",
            "name".into(),
            "'Drive'".into(),
        ),
        (
            "file",
            "drive_files",
            "name, file_id".into(),
            format!("'File', '{f4}'"),
        ),
    ];
    for (_, table, cols, values) in &rows {
        let sql = format!(
            "INSERT INTO {table} (id, household_id, created_by, space_id, {cols})
             VALUES (gen_random_uuid(), $1::uuid, $2::uuid, $3::uuid, {values})"
        );
        let q = sqlx::query(&sql).bind(household).bind(user);
        let r = q.bind(family.as_str()).execute(&db).await;
        r.unwrap_or_else(|e| panic!("{table}: {e}"));
    }
    let all = shared(&app, &mom, "").await;
    let mut want: Vec<&str> = rows.iter().map(|r| r.0).collect();
    want.sort();
    let got: Vec<&str> = all["counts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["kind"].as_str().unwrap())
        .collect();
    assert_eq!(got, want);
    assert_eq!(all["items"].as_array().unwrap().len(), rows.len());
    assert!(
        all["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["can_change"] == true),
        "{all}"
    );
    assert_eq!(one(&all, "File")["path"], "shared/Files/File");
    assert_eq!(one(&all, "Drive")["path"], "shared/Files/Drive");
    // The kinds `POST /spaces/share` takes are all here.
    for (kind, table, ..) in rows.iter().filter(|r| !r.1.starts_with("drive")) {
        let id: String = sqlx::query_scalar(&format!(
            "SELECT id::text FROM {table} WHERE created_by = $1::uuid"
        ))
        .bind(user)
        .fetch_one(&db)
        .await
        .unwrap();
        let body = json!({"kind": kind, "id": id, "space": "mine"});
        let r = ok(&app, "POST", "/api/spaces/share", &mom, Some(body)).await;
        assert_eq!(r["space_id"], mine, "{kind}");
    }
    assert_eq!(
        names(&shared(&app, &mom, "").await),
        ["file:File", "files_folder:Drive"]
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn only_what_the_member_added_and_others_see(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    let (dad, dad_id) = join(&app, &mom, "dad@example.com", json!({"role": "member"})).await;
    // With a third member, the space of two of them isn't Family.
    join(&app, &mom, "zoe@example.com", json!({"role": "member"})).await;
    list(&app, &mom, "Private", "mine").await;
    let groceries = list(&app, &mom, "Groceries", "family").await;
    list(&app, &dad, "Hardware", "family").await;
    let body = json!({"members": [dad_id]});
    let gifts = ok(&app, "POST", "/api/spaces/for", &mom, Some(body)).await;
    let gifts = gifts["id"].as_str().unwrap();
    list(&app, &mom, "Gifts 100%", gifts).await;

    // A space the member didn't select hides nothing here.
    let family = family_space(&app, &mom).await;
    let body = json!({"selected": [family]});
    let view = ok(&app, "PUT", "/api/spaces/view", &mom, Some(body)).await;
    assert_eq!(view["selected"], json!([family]));
    let all = shared(&app, &mom, "").await;
    let both = ["shopping_list:Gifts 100%", "shopping_list:Groceries"];
    assert_eq!(names(&all), both);
    assert_eq!(
        all["counts"],
        json!([{"kind": "shopping_list", "count": 2}])
    );
    assert_eq!(
        names(&shared(&app, &dad, "").await),
        ["shopping_list:Hardware"]
    );
    let only = shared(&app, &mom, &format!("?space={gifts}")).await;
    assert_eq!(names(&only), both[..1]);
    assert_eq!(names(&shared(&app, &mom, "?q=0%25").await), both[..1]);
    assert!(names(&shared(&app, &mom, "?kind=album").await).is_empty());
    let r = send(
        &app,
        "GET",
        "/api/spaces/shared?kind=nope",
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.status, 400);
    let r = send(
        &app,
        "GET",
        "/api/spaces/shared?cursor=nope",
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.status, 400);
    assert_eq!(
        send(&app, "GET", "/api/spaces/shared", None, None)
            .await
            .status,
        401
    );

    // A calendar comes without its events; an event in someone else's comes alone.
    let body = json!({"name": "School", "space": "family"});
    let school = ok(&app, "POST", "/api/calendars", &mom, Some(body)).await;
    for (who, title, cal) in [
        (&mom, "Play", Some(&school["id"])),
        (&dad, "Match", Some(&school["id"])),
        (&dad, "Lunch", None),
    ] {
        let mut e = json!({"title": title, "space": "family",
            "starts_at": "2026-12-09T09:00:00Z", "ends_at": "2026-12-09T10:00:00Z"});
        if let Some(c) = cal {
            e["calendar_id"] = c.clone();
        }
        ok(&app, "POST", "/api/events", who, Some(e)).await;
    }
    let all = shared(&app, &mom, "").await;
    assert_eq!(names(&all), ["calendar:School", both[0], both[1]]);
    assert_eq!(one(&all, "School")["can_change"], true);
    let his = shared(&app, &dad, "?kind=event").await;
    assert_eq!(names(&his), ["event:Lunch", "event:Match"]);

    // A Family calendar is the managers', even for the member who made it.
    sqlx::query("UPDATE calendars SET created_by = $1::uuid WHERE name = 'School'")
        .bind(&dad_id)
        .execute(&db)
        .await
        .unwrap();
    let his = shared(&app, &dad, "?kind=calendar").await;
    assert_eq!(one(&his, "School")["can_change"], false);

    // An app turned off takes its items away; another household has its own.
    let body = json!({"kind": "shopping_list", "id": groceries, "space": "mine"});
    ok(&app, "POST", "/api/spaces/share", &mom, Some(body)).await;
    assert_eq!(
        names(&shared(&app, &mom, "?kind=shopping_list").await),
        both[..1]
    );
    let on = json!({"enabled": ["money", "shopping"]});
    ok(&app, "PUT", "/api/households/current/apps", &mom, Some(on)).await;
    assert_eq!(names(&shared(&app, &mom, "").await), both[..1]);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn files_are_listed_from_the_top(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let (dad, _) = join(&app, &mom, "dad@example.com", json!({"role": "member"})).await;
    for (parent, name) in [("shared/Files", "House"), ("shared/Files/House", "Plans")] {
        let body = json!({"parent": parent, "name": name});
        ok(&app, "POST", "/api/files/folders", &mom, Some(body)).await;
    }
    put(
        &app,
        &mom,
        "shared/Files/House/Plans",
        "roof.txt",
        b"roof",
        "ask",
    )
    .await;
    put(
        &app,
        &dad,
        "shared/Files/House/Plans",
        "door.txt",
        b"door",
        "ask",
    )
    .await;
    put(&app, &mom, "shared/Files", "note.txt", b"note", "ask").await;
    let all = shared(&app, &mom, "").await;
    assert_eq!(names(&all), ["file:note.txt", "files_folder:House"]);
    assert_eq!(one(&all, "House")["path"], "shared/Files/House");
    let his = shared(&app, &dad, "").await;
    assert_eq!(
        one(&his, "door.txt")["path"],
        "shared/Files/House/Plans/door.txt"
    );
    // In the Trash with its folder: shared no more.
    let body = json!({"paths": ["shared/Files/House"]});
    ok(&app, "POST", "/api/files/delete", &mom, Some(body)).await;
    assert_eq!(names(&shared(&app, &mom, "").await), ["file:note.txt"]);
    assert!(names(&shared(&app, &dad, "").await).is_empty());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn pages_follow_each_other(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    list(&app, &mom, "First", "family").await;
    // Added at the same time: the id tells them apart.
    sqlx::query(
        "INSERT INTO shopping_lists (id, household_id, name, space_id, created_by)
         SELECT gen_random_uuid(), household_id, 'L' || n, space_id, created_by
         FROM shopping_lists, generate_series(1, 119) n WHERE name = 'First'",
    )
    .execute(&db)
    .await
    .unwrap();
    let mut seen = vec![];
    let mut query = String::new();
    for size in [50, 50, 20] {
        let page = shared(&app, &mom, &query).await;
        let items = page["items"].as_array().unwrap();
        assert_eq!(items.len(), size);
        assert_eq!(
            page["counts"].as_array().unwrap().is_empty(),
            !query.is_empty()
        );
        seen.extend(items.iter().map(|i| i["id"].to_string()));
        query = format!("?cursor={}", page["next_cursor"].as_str().unwrap_or("end"));
    }
    assert_eq!(query, "?cursor=end");
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 120);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn what_waits_for_a_guardian_can_be_taken_back(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let child = json!({"role": "member", "profile": "child"});
    let (kid, _) = join(&app, &mom, "leo@example.com", child).await;
    let (s, doc) = crate::guests::upload(&app, &kid, "drawing.txt", "family").await;
    assert_eq!(s, 201);
    let family = family_space(&app, &kid).await;
    let all = shared(&app, &kid, "").await;
    let item = &all["items"][0];
    assert_eq!(
        (&item["kind"], &item["id"]),
        (&json!("document"), &doc["id"])
    );
    assert_eq!(item["waiting_for"], family);
    assert_ne!(item["space_id"], family);
    let there = format!("?space={}", family.as_str().unwrap());
    assert_eq!(
        shared(&app, &kid, &there).await["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // The guardian didn't add it.
    assert!(names(&shared(&app, &mom, "").await).is_empty());

    let body = json!({"kind": "document", "id": doc["id"], "space": "mine"});
    ok(&app, "POST", "/api/spaces/share", &kid, Some(body)).await;
    assert!(names(&shared(&app, &kid, "").await).is_empty());
    let approvals = ok(&app, "GET", "/api/households/current/approvals", &mom, None).await;
    assert!(!approvals.to_string().contains("drawing"), "{approvals}");
}
