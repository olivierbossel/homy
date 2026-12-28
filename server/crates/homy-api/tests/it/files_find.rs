use crate::common;
use crate::files_ops::put;
use crate::files_view::{member, names};
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn get(app: &Router, token: &str, uri: &str) -> Value {
    let r = send(app, "GET", uri, Some(token), None).await;
    assert_eq!(r.status, 200, "{uri}: {:?}", r.json);
    r.json
}

async fn search(app: &Router, token: &str, q: &str) -> Value {
    get(app, token, &format!("/api/files/search?{q}")).await
}

fn paths(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn search_finds_names_the_member_can_see(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let dad = member(&app, &mom, "dad@example.com").await;

    let r = send(
        &app,
        "POST",
        "/api/files/folders",
        Some(&mom),
        Some(json!({"parent": "shared/Files", "name": "Été 2026"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    for (folder, name) in [
        ("shared/Files", "lease.txt"),
        ("shared/Files/Été 2026", "été-notes.txt"),
        ("owner/Files", "secret-ete.txt"),
    ] {
        let (s, v) = put(&app, &mom, folder, name, b"beach", "ask").await;
        assert_eq!(s, 201, "{folder}: {v:?}");
    }

    // Names, without case or accents; folders too.
    let r = search(&app, &mom, "q=ETE").await;
    assert_eq!(names(&r, "folders"), vec!["Été 2026"]);
    let mut files = names(&r, "files");
    files.sort();
    assert_eq!(files, vec!["secret-ete.txt", "été-notes.txt"]);
    // Dad doesn't find Mom's private file.
    let r = search(&app, &dad, "q=ete").await;
    assert_eq!(names(&r, "files"), vec!["été-notes.txt"]);
    // Within a folder, and by type.
    let r = search(&app, &mom, "q=ete&within=shared/Files").await;
    assert_eq!(names(&r, "folders"), vec!["Été 2026"]);
    assert_eq!(names(&r, "files"), vec!["été-notes.txt"]);
    let r = search(&app, &mom, "q=ete&type=folder").await;
    assert!(names(&r, "files").is_empty());
    let r = search(&app, &mom, "q=ete&type=image").await;
    assert!(names(&r, "files").is_empty() && names(&r, "folders").is_empty());
    // Nothing, and a folder that isn't there.
    assert!(names(&search(&app, &mom, "q=zzz").await, "files").is_empty());
    let r = send(
        &app,
        "GET",
        "/api/files/search?q=a&within=nowhere",
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn favorites_follow_what_they_pin_and_recents_remember(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let dad = member(&app, &mom, "dad@example.com").await;
    for (parent, name) in [("shared/Files", "Plans"), ("shared/Files", "Archive")] {
        let r = send(
            &app,
            "POST",
            "/api/files/folders",
            Some(&mom),
            Some(json!({"parent": parent, "name": name})),
        )
        .await;
        assert_eq!(r.status, 201, "{:?}", r.json);
    }
    let (s, v) = put(&app, &mom, "shared/Files", "lease.txt", b"the lease", "ask").await;
    assert_eq!(s, 201, "{v:?}");

    let fav = |path: &str| json!({ "path": path });
    for p in [
        "shared/Files/Plans",
        "shared/Files/lease.txt",
        "shared/Files",
    ] {
        let r = send(
            &app,
            "POST",
            "/api/files/favorites",
            Some(&mom),
            Some(fav(p)),
        )
        .await;
        assert_eq!(r.status, 200, "{p}: {:?}", r.json);
    }
    // Twice is fine.
    let r = send(
        &app,
        "POST",
        "/api/files/favorites",
        Some(&mom),
        Some(fav("shared/Files")),
    )
    .await;
    assert_eq!(
        paths(&r.json),
        vec![
            "shared/Files/Plans",
            "shared/Files/lease.txt",
            "shared/Files"
        ]
    );
    assert_eq!(r.json[0]["folder"], true);
    assert_eq!(r.json[1]["folder"], false);
    let r = send(
        &app,
        "POST",
        "/api/files/favorites",
        Some(&mom),
        Some(fav("shared/Nope")),
    )
    .await;
    assert_eq!(r.status, 404);
    // Favorites are each member's own.
    assert_eq!(get(&app, &dad, "/api/files/favorites").await, json!([]));

    // A moved folder and a renamed file stay pinned, where they are now.
    let r = send(
        &app,
        "POST",
        "/api/files/transfer",
        Some(&mom),
        Some(json!({"paths": ["shared/Files/Plans"], "target": "shared/Files/Archive", "copy": false})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/files/rename",
        Some(&mom),
        Some(json!({"path": "shared/Files/lease.txt", "name": "Lease 2026.txt"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let favs = get(&app, &mom, "/api/files/favorites").await;
    assert_eq!(
        paths(&favs),
        vec![
            "shared/Files/Archive/Plans",
            "shared/Files/Lease 2026.txt",
            "shared/Files"
        ]
    );
    let id = favs[2]["id"].as_str().unwrap();
    let r = send(
        &app,
        "DELETE",
        &format!("/api/files/favorites/{id}"),
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(paths(&r.json).len(), 2);
    // A trashed favorite disappears.
    let r = send(
        &app,
        "POST",
        "/api/files/delete",
        Some(&mom),
        Some(json!({"paths": ["shared/Files/Archive"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(
        paths(&get(&app, &mom, "/api/files/favorites").await),
        vec!["shared/Files/Lease 2026.txt"]
    );

    // Recents: what was opened lately, newest first; uploads count.
    let r = send(
        &app,
        "POST",
        "/api/files/recent",
        Some(&mom),
        Some(fav("shared/Files/Lease 2026.txt")),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    assert_eq!(
        paths(&get(&app, &mom, "/api/files/recent").await),
        vec!["shared/Files/Lease 2026.txt"]
    );
    assert_eq!(get(&app, &dad, "/api/files/recent").await, json!([]));
    // Dad can't record what he can't see.
    put(&app, &mom, "owner/Files", "mine.txt", b"x", "ask").await;
    let r = send(
        &app,
        "POST",
        "/api/files/recent",
        Some(&dad),
        Some(fav("owner/Files/mine.txt")),
    )
    .await;
    assert_eq!(r.status, 404);
}
