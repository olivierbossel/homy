//! The top of Files follows the spaces the member selected.
use crate::common;
use crate::files_ops::put;
use crate::files_view::{get_raw, names, png, upload, zip_entries};
use crate::guests::join;
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn get(app: &Router, token: &str, uri: &str) -> Value {
    let r = send(app, "GET", uri, Some(token), None).await;
    assert_eq!(r.status, 200, "{uri}: {:?}", r.json);
    r.json
}

async fn post(app: &Router, token: &str, uri: &str, body: Value) -> Value {
    let r = send(app, "POST", uri, Some(token), Some(body)).await;
    assert!(r.status < 300, "{uri}: {:?}", r.json);
    r.json
}

async fn select(app: &Router, token: &str, spaces: &[&str]) {
    let body = json!({"selected": spaces});
    let r = send(app, "PUT", "/api/spaces/view", Some(token), Some(body)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

fn paths(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect();
    out.sort();
    out
}

async fn top(app: &Router, token: &str) -> Vec<String> {
    get(app, token, "/api/files/tree").await["folders"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn files_show_the_selected_spaces(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let (dad, _) = join(&app, &mom, "dad@example.com", json!({"role": "member"})).await;
    let (_, ana) = join(&app, &mom, "ana@example.com", json!({"role": "member"})).await;
    let (leo, _) = join(
        &app,
        &mom,
        "leo@example.com",
        json!({"role": "member", "profile": "child"}),
    )
    .await;
    post(
        &app,
        &mom,
        "/api/spaces",
        json!({"name": "Parents", "members": [{"user_id": ana}]}),
    )
    .await;
    for (token, folder, name) in [
        (&mom, "owner/Files", "plan mine.txt"),
        (&mom, "shared/Files", "plan family.txt"),
        (&mom, "spaces/Parents/Files", "plan parents.txt"),
        (&leo, "leo/Files", "plan leo.txt"),
        (&dad, "dad/Files", "plan dad.txt"),
    ] {
        let (s, v) = put(&app, token, folder, name, b"x", "ask").await;
        assert_eq!(s, 201, "{folder}: {v:?}");
    }

    // Each space says its folder, so the app can name any path.
    let spaces = get(&app, &mom, "/api/spaces").await;
    let id = |folder: &str| {
        spaces
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["folder"] == folder)
            .unwrap_or_else(|| panic!("no {folder} in {spaces:?}"))["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let (mine, family, parents, child) =
        (id("owner"), id("shared"), id("spaces/Parents"), id("leo"));
    assert_eq!(spaces.as_array().unwrap().len(), 4, "not Dad's");

    for p in ["owner/Files", "shared/Files", "spaces/Parents/Files"] {
        post(&app, &mom, "/api/files/favorites", json!({"path": p})).await;
    }

    // Mine and Family: nothing of the other spaces, anywhere in Files.
    select(&app, &mom, &[&mine, &family]).await;
    let home = get(&app, &mom, "/api/files/tree").await;
    assert_eq!(names(&home, "folders"), vec!["owner", "shared"]);
    assert_eq!(home["total_files"], 2);
    let found = get(&app, &mom, "/api/files/search?q=plan").await;
    assert_eq!(
        paths(&found["files"]),
        vec!["owner/Files/plan mine.txt", "shared/Files/plan family.txt"]
    );
    assert_eq!(
        paths(&get(&app, &mom, "/api/files/favorites").await),
        vec!["owner/Files", "shared/Files"]
    );
    assert_eq!(
        paths(&get(&app, &mom, "/api/files/recent").await),
        vec!["owner/Files/plan mine.txt", "shared/Files/plan family.txt"]
    );
    let (s, _, zip) = get_raw(&app, &mom, "/api/files/zip").await;
    assert_eq!(s, 200);
    let entries: Vec<String> = zip_entries(&zip).into_iter().map(|e| e.0).collect();
    assert_eq!(
        entries,
        vec!["owner/Files/plan mine.txt", "shared/Files/plan family.txt"]
    );

    // A link into a space that isn't selected still opens, and searches there.
    let there = get(&app, &mom, "/api/files/tree?path=spaces/Parents/Files").await;
    assert_eq!(names(&there, "files"), vec!["plan parents.txt"]);
    let found = get(
        &app,
        &mom,
        "/api/files/search?q=plan&within=spaces/Parents/Files",
    )
    .await;
    assert_eq!(names(&found, "files"), vec!["plan parents.txt"]);

    // All of them: her own, Family, the shared space (without `spaces`), then the child's.
    select(&app, &mom, &[&child, &parents, &family, &mine]).await;
    assert_eq!(
        top(&app, &mom).await,
        vec![
            "owner/Files",
            "shared/Files",
            "spaces/Parents/Files",
            "leo/Files"
        ]
    );
    assert_eq!(
        paths(&get(&app, &mom, "/api/files/favorites").await).len(),
        3,
        "pins come back with their space"
    );
    // The names of spaces' folders are not results.
    for q in ["shared", "spaces", "leo", "files"] {
        let found = get(&app, &mom, &format!("/api/files/search?q={q}&type=folder")).await;
        assert!(names(&found, "folders").is_empty(), "{q}: {found:?}");
    }

    // Another adult's space never shows, nor a shared space one isn't in.
    assert_eq!(top(&app, &dad).await, vec!["dad/Files", "shared/Files"]);
    let r = send(&app, "GET", "/api/files/tree?path=leo", Some(&dad), None).await;
    assert_eq!(r.status, 404);
    let r = send(&app, "GET", "/api/files/tree?path=dad", Some(&mom), None).await;
    assert_eq!(r.status, 404);
}

/// Photos, documents and the Inbox have their own apps: Files shows only its own files.
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn files_show_only_the_files_area(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    upload(&app, &mom, "/api/photos", "plan.png", &png(), "family").await;
    upload(&app, &mom, "/api/documents", "plan.txt", b"a", "family").await;
    upload(&app, &mom, "/api/inbox", "plan scan.txt", b"b", "family").await;

    // Nothing of them is counted, found or downloaded.
    let home = get(&app, &mom, "/api/files/tree").await;
    assert_eq!(names(&home, "folders"), vec!["owner", "shared"]);
    assert_eq!(home["total_files"], 0, "{home:?}");
    assert_eq!(home["folders"][1]["kind"], "space");
    assert_eq!(home["folders"][1]["can_edit"], true);
    let found = get(&app, &mom, "/api/files/search?q=plan").await;
    assert!(names(&found, "files").is_empty(), "{found:?}");
    let (s, _, _) = get_raw(&app, &mom, "/api/files/zip").await;
    assert_eq!(s, 404);

    let (s, v) = put(&app, &mom, "shared/Files", "plan.md", b"# Plan", "ask").await;
    assert_eq!(s, 201, "{v:?}");
    let home = get(&app, &mom, "/api/files/tree").await;
    assert_eq!(home["total_files"], 1);
    assert_eq!(home["folders"][1]["files"], 1);
    let found = get(&app, &mom, "/api/files/search?q=plan").await;
    assert_eq!(names(&found, "files"), vec!["plan.md"]);
    let (_, _, zip) = get_raw(&app, &mom, "/api/files/zip").await;
    let entries: Vec<String> = zip_entries(&zip).into_iter().map(|e| e.0).collect();
    assert_eq!(entries, vec!["shared/Files/plan.md"]);

    // They can't be pinned, and opening one elsewhere isn't a recent file.
    for path in ["shared/Documents/plan.txt", "shared/Photos", "shared"] {
        let body = Some(json!({"path": path}));
        let r = send(&app, "POST", "/api/files/favorites", Some(&mom), body).await;
        assert_eq!(r.status, 404, "{path}: {:?}", r.json);
    }
    post(
        &app,
        &mom,
        "/api/files/recent",
        json!({"path": "shared/Documents/plan.txt"}),
    )
    .await;
    assert_eq!(
        paths(&get(&app, &mom, "/api/files/recent").await),
        vec!["shared/Files/plan.md"]
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn emptying_the_trash_leaves_what_it_does_not_list(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let (_, ana) = join(&app, &mom, "ana@example.com", json!({"role": "member"})).await;
    let made = post(
        &app,
        &mom,
        "/api/spaces",
        json!({"name": "Parents", "members": [{"user_id": ana}]}),
    )
    .await;
    let parents = made["id"].as_str().unwrap().to_string();
    let spaces = get(&app, &mom, "/api/spaces").await;
    let family = spaces
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["kind"] == "family")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    put(&app, &mom, "shared/Files", "a.txt", b"a", "ask").await;
    put(&app, &mom, "spaces/Parents/Files", "b.txt", b"b", "ask").await;
    post(
        &app,
        &mom,
        "/api/files/delete",
        json!({"paths": ["shared/Files/a.txt", "spaces/Parents/Files/b.txt"]}),
    )
    .await;
    let listed = |v: Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|i| i["name"].as_str().unwrap().to_string())
            .collect()
    };

    select(&app, &mom, &[&family]).await;
    assert_eq!(
        listed(get(&app, &mom, "/api/files/trash").await),
        vec!["a.txt"]
    );
    let r = send(&app, "DELETE", "/api/files/trash", Some(&mom), None).await;
    assert_eq!(r.status, 204);
    assert!(listed(get(&app, &mom, "/api/files/trash").await).is_empty());

    select(&app, &mom, &[&family, &parents]).await;
    let trash = get(&app, &mom, "/api/files/trash").await;
    assert_eq!(listed(trash.clone()), vec!["b.txt"]);
    // And it can still be restored.
    let ids = json!({"ids": [trash[0]["id"]]});
    post(&app, &mom, "/api/files/trash/restore", ids).await;
    let there = get(&app, &mom, "/api/files/tree?path=spaces/Parents/Files").await;
    assert_eq!(names(&there, "files"), vec!["b.txt"]);
}
