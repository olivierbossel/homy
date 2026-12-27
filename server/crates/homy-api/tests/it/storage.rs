use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::path::{Path, PathBuf};

fn temp_root() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("homy-storage-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

async fn upload(app: &Router, token: &str, filename: &str, text: &str) -> Value {
    let boundary = "homyboundary";
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\nfamily\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: text/plain\r\n\r\n{text}\r\n--{boundary}--\r\n"
        )
        .as_bytes(),
    );
    let req = Request::post("/api/documents")
        .header("authorization", format!("Bearer {token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(status, 201, "{v:?}");
    v
}

async fn download(app: &Router, token: &str, id: &str) -> (u16, Vec<u8>) {
    let req = Request::get(format!("/api/documents/{id}/file"))
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let (status, _, body) = send_raw(app, req).await;
    (status, body)
}

async fn add_folder_storage(app: &Router, t: &str, dir: &Path) -> String {
    let r = send(
        app,
        "POST",
        "/api/storage/locations",
        Some(t),
        Some(json!({
            "name": "NAS",
            "settings": {"kind": "folder", "path": dir.display().to_string()}
        })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["root"], "Homy");
    assert_eq!(r.json["status"], "ok");
    r.json["id"].as_str().unwrap().to_string()
}

async fn route(app: &Router, t: &str, target: &str, location: Option<&str>, move_existing: bool) {
    let r = send(
        app,
        "PUT",
        "/api/storage/routes",
        Some(t),
        Some(json!({
            "routes": [{"target": target, "location_id": location}],
            "move_existing": move_existing
        })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn files_move_to_a_storage_under_readable_paths(db: PgPool) {
    let dir = temp_root();
    let roots = dir.display().to_string();
    let (app, state) = test_app_with_state(db.clone(), &[("HOMY_STORAGE_ROOTS", &roots)]);
    let t = owner(&app).await;

    // Stored on the Homy server before any storage is connected.
    let before = upload(&app, &t, "notes.txt", "old notes").await;
    drain(&state, 20).await;

    let nas = add_folder_storage(&app, &t, &dir).await;
    route(&app, &t, "documents", Some(&nas), false).await;
    let overview = send(&app, "GET", "/api/storage", Some(&t), None).await;
    assert_eq!(overview.status, 200);
    assert_eq!(overview.json["allowed"], true);
    let docs_route = overview.json["routes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["target"] == "documents")
        .unwrap()
        .clone();
    assert_eq!(docs_route["location_id"], nas.as_str());

    // A new upload lands under shared/Documents on the storage.
    let doc = upload(&app, &t, "lease.txt", "the lease").await;
    let id = doc["id"].as_str().unwrap().to_string();
    drain(&state, 20).await;
    let lease = dir.join("Homy/shared/Documents/lease.txt");
    assert_eq!(std::fs::read_to_string(&lease).unwrap(), "the lease");
    assert_eq!(download(&app, &t, &id).await, (200, b"the lease".to_vec()));
    // The file that was already there stays on the server until asked.
    assert!(!dir.join("Homy/shared/Documents/notes.txt").exists());

    // Renaming and filing move the file too.
    let folder = send(
        &app,
        "POST",
        "/api/folders",
        Some(&t),
        Some(json!({"name": "Home"})),
    )
    .await;
    let r = send(
        &app,
        "PATCH",
        &format!("/api/documents/{id}"),
        Some(&t),
        Some(json!({"title": "Lease: 2026", "folder_id": folder.json["id"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    drain(&state, 20).await;
    assert!(!lease.exists());
    let moved = dir.join("Homy/shared/Documents/Home/Lease_ 2026.txt");
    assert_eq!(std::fs::read_to_string(&moved).unwrap(), "the lease");
    let r = send(
        &app,
        "PATCH",
        &format!("/api/folders/{}", folder.json["id"].as_str().unwrap()),
        Some(&t),
        Some(json!({"name": "House"})),
    )
    .await;
    assert_eq!(r.status, 200);
    drain(&state, 20).await;
    assert!(
        dir.join("Homy/shared/Documents/House/Lease_ 2026.txt")
            .exists()
    );

    // Two documents with the same title get " (2)".
    let twin = upload(&app, &t, "notes.txt", "other notes").await;
    drain(&state, 20).await;
    assert!(dir.join("Homy/shared/Documents/notes.txt").exists());

    // Moving existing files brings the old one over too, beside its twin.
    let moves = send(&app, "POST", "/api/storage/moves", Some(&t), None).await;
    assert_eq!(moves.status, 200);
    assert!(moves.json["pending"].as_i64().unwrap() >= 1);
    drain(&state, 50).await;
    assert_eq!(
        std::fs::read_to_string(dir.join("Homy/shared/Documents/notes (2).txt")).unwrap(),
        "old notes"
    );
    let before_id = before["id"].as_str().unwrap();
    assert_eq!(
        download(&app, &t, before_id).await,
        (200, b"old notes".to_vec())
    );

    // The storage can't be removed while files are on it.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/storage/locations/{nas}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json);
    let list = send(&app, "GET", "/api/storage", Some(&t), None).await;
    assert_eq!(list.json["locations"][0]["files"], 3);

    // Emptying it brings everything back to the server, then it can go.
    let r = send(
        &app,
        "POST",
        &format!("/api/storage/locations/{nas}/empty"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    drain(&state, 50).await;
    assert!(!moved.exists());
    for d in [&id, before_id, twin["id"].as_str().unwrap()] {
        assert_eq!(download(&app, &t, d).await.0, 200);
    }
    let r = send(
        &app,
        "DELETE",
        &format!("/api/storage/locations/{nas}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);

    // Deleting a document deletes its file on the storage.
    let nas = add_folder_storage(&app, &t, &dir).await;
    route(&app, &t, "default", Some(&nas), true).await;
    drain(&state, 50).await;
    let gone = dir.join("Homy/shared/Documents/notes.txt");
    assert!(gone.exists());
    let twin_id = twin["id"].as_str().unwrap();
    let r = send(
        &app,
        "DELETE",
        &format!("/api/documents/{twin_id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    drain(&state, 20).await;
    assert!(!gone.exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_unreachable_storage_answers_503_and_recovers(db: PgPool) {
    let dir = temp_root();
    let roots = dir.display().to_string();
    let (app, state) = test_app_with_state(db.clone(), &[("HOMY_STORAGE_ROOTS", &roots)]);
    let t = owner(&app).await;
    let nas = add_folder_storage(&app, &t, &dir).await;
    route(&app, &t, "default", Some(&nas), false).await;
    let doc = upload(&app, &t, "lease.txt", "the lease").await;
    let id = doc["id"].as_str().unwrap().to_string();
    drain(&state, 20).await;
    assert!(dir.join("Homy/shared/Documents/lease.txt").exists());

    // The NAS goes away: here, its folder becomes a plain file.
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, "x").unwrap();
    sqlx::query(
        "UPDATE storage_locations SET config = jsonb_set(config, '{path}', to_jsonb($2::text)),
                updated_at = now() WHERE id = $1::uuid",
    )
    .bind(&nas)
    .bind(blocker.display().to_string())
    .execute(&db)
    .await
    .unwrap();
    let r = send(
        &app,
        "GET",
        &format!("/api/documents/{id}/file"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 503, "{:?}", r.json);
    assert!(
        r.json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("can't be reached")
    );
    let r = send(
        &app,
        "POST",
        &format!("/api/storage/locations/{nas}/check"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["status"], "unreachable", "{:?}", r.json);

    // Uploads still work: the file waits on the server.
    let doc2 = upload(&app, &t, "later.txt", "later").await;
    let id2 = doc2["id"].as_str().unwrap().to_string();
    drain(&state, 5).await;
    assert_eq!(download(&app, &t, &id2).await, (200, b"later".to_vec()));
    let waiting = send(&app, "GET", "/api/storage", Some(&t), None).await;
    assert_eq!(waiting.json["moves"]["pending"], 1, "{:?}", waiting.json);

    // Back again: the check says so and the waiting file moves.
    sqlx::query(
        "UPDATE storage_locations SET config = jsonb_set(config, '{path}', to_jsonb($2::text)),
                updated_at = now() WHERE id = $1::uuid",
    )
    .bind(&nas)
    .bind(dir.display().to_string())
    .execute(&db)
    .await
    .unwrap();
    let r = send(
        &app,
        "POST",
        &format!("/api/storage/locations/{nas}/check"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["status"], "ok", "{:?}", r.json);
    drain(&state, 20).await;
    assert!(dir.join("Homy/shared/Documents/later.txt").exists());
    assert_eq!(download(&app, &t, &id).await.0, 200);
    std::fs::remove_dir_all(dir).unwrap();
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn who_may_connect_what(db: PgPool) {
    let dir = temp_root();
    let roots = dir.display().to_string();
    let (app, _state) = test_app_with_state(
        db.clone(),
        &[
            ("HOMY_STORAGE_ROOTS", &roots),
            ("HOMY_ALLOW_SIGNUP", "true"),
        ],
    );
    let t = owner(&app).await; // the first user: installation admin too

    // Members don't manage storage.
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let m = register(&app, "kid@example.com", inv.json["code"].as_str()).await;
    let m = m.json["token"].as_str().unwrap().to_string();
    assert_eq!(
        send(&app, "GET", "/api/storage", Some(&m), None)
            .await
            .status,
        403
    );

    // Folders only under HOMY_STORAGE_ROOTS, and only for admins.
    let r = send(
        &app,
        "POST",
        "/api/storage/locations",
        Some(&t),
        Some(json!({"name": "Etc", "settings": {"kind": "folder", "path": "/etc"}})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    let other = register(&app, "other@example.com", None).await;
    let other = other.json["token"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        "/api/storage/locations",
        Some(&other),
        Some(json!({"name": "Mine", "settings": {"kind": "folder", "path": roots}})),
    )
    .await;
    assert_eq!(r.status, 403, "{:?}", r.json);

    // A storage that doesn't answer isn't saved.
    let r = send(
        &app,
        "POST",
        "/api/storage/locations/test",
        Some(&other),
        Some(json!({"name": "Dav", "settings": {
            "kind": "webdav", "url": "http://127.0.0.1:9/dav", "username": "u", "password": "p"
        }})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    assert!(
        r.json["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("Couldn't connect")
    );

    // The installation can keep storages off private networks…
    let r = send(
        &app,
        "PATCH",
        "/api/instance/settings",
        Some(&t),
        Some(json!({"storage_private_networks": false})),
    )
    .await;
    assert_eq!(r.json["storage_private_networks"], false);
    let r = send(
        &app,
        "POST",
        "/api/storage/locations",
        Some(&other),
        Some(
            json!({"name": "Dav", "settings": {"kind": "webdav", "url": "http://127.0.0.1:9/dav"}}),
        ),
    )
    .await;
    assert_eq!(r.status, 400);
    assert!(
        r.json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("private network"),
        "{:?}",
        r.json
    );

    // …or turn them off.
    send(
        &app,
        "PATCH",
        "/api/instance/settings",
        Some(&t),
        Some(json!({"external_storage": "off"})),
    )
    .await;
    let r = send(&app, "GET", "/api/storage", Some(&other), None).await;
    assert_eq!(r.json["allowed"], false);
    let r = send(
        &app,
        "POST",
        "/api/storage/locations",
        Some(&other),
        Some(json!({"name": "Dav", "settings": {"kind": "webdav", "url": "https://dav.example.com"}})),
    )
    .await;
    assert_eq!(r.status, 403);
    std::fs::remove_dir_all(dir).unwrap();
}

/// With `HOMY_TEST_WEBDAV` (e.g. `http://127.0.0.1:8081/`, homy/homy), against a real server:
/// secrets are kept but never returned, and files move there.
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn webdav_storage_keeps_secrets(db: PgPool) {
    let Some(url) = std::env::var("HOMY_TEST_WEBDAV")
        .ok()
        .filter(|v| !v.is_empty())
    else {
        return;
    };
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let root = format!("homy-test-{}", uuid::Uuid::now_v7());
    let r = send(
        &app,
        "POST",
        "/api/storage/locations",
        Some(&t),
        Some(json!({"name": "Dav", "root": root, "settings": {
            "kind": "webdav", "url": url, "username": "homy", "password": "homy"
        }})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert!(!r.json.to_string().contains("\"homy\"\"password\""));
    assert_eq!(r.json["secrets"], json!(["password"]));
    assert!(r.json["config"].get("password").is_none());
    let id = r.json["id"].as_str().unwrap().to_string();
    // Renaming keeps the password.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/storage/locations/{id}"),
        Some(&t),
        Some(json!({"name": "Dav 2", "settings": {"kind": "webdav", "url": url, "username": "homy"}})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["secrets"], json!(["password"]));
    route(&app, &t, "default", Some(&id), false).await;
    let doc = upload(&app, &t, "dav.txt", "over webdav").await;
    drain(&state, 20).await;
    let (status, body) = download(&app, &t, doc["id"].as_str().unwrap()).await;
    assert_eq!((status, body), (200, b"over webdav".to_vec()));
    let r = send(&app, "GET", "/api/storage", Some(&t), None).await;
    assert_eq!(r.json["locations"][0]["files"], 1, "{:?}", r.json);
}

fn folder_names(listing: &Value) -> Vec<&str> {
    let folders = listing["folders"].as_array().unwrap();
    folders
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_storage_is_browsed_from_its_form(db: PgPool) {
    let dir = temp_root();
    let roots = dir.display().to_string();
    let (app, _) = test_app_with_state(db, &[("HOMY_STORAGE_ROOTS", &roots)]);
    let t = owner(&app).await;
    std::fs::create_dir_all(dir.join("Backups")).unwrap();
    let body = |path: &str| {
        json!({
            "settings": {"kind": "folder", "path": roots}, "path": path
        })
    };

    let browse = "/api/storage/folders/browse";
    let r = send(&app, "POST", browse, Some(&t), Some(body(""))).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(folder_names(&r.json), ["Backups"]);

    // Looking around leaves nothing behind.
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    let r = send(&app, "GET", "/api/storage", Some(&t), None).await;
    assert_eq!(r.json["locations"], json!([]));

    let make = "/api/storage/folders";
    let r = send(&app, "POST", make, Some(&t), Some(body("Backups/Homy"))).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["path"], "Backups/Homy");
    assert!(dir.join("Backups/Homy").is_dir());
    let r = send(&app, "POST", make, Some(&t), Some(body(""))).await;
    assert_eq!(r.status, 400);

    // Settings Homy wouldn't save can't be browsed either.
    let outside = json!({"settings": {"kind": "folder", "path": "/"}, "path": ""});
    let r = send(&app, "POST", browse, Some(&t), Some(outside)).await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_admin_browses_the_servers_folders(db: PgPool) {
    let dir = temp_root();
    let secret = temp_root();
    std::fs::create_dir_all(secret.join("inside")).unwrap();
    std::fs::create_dir_all(dir.join("nas/films")).unwrap();
    std::os::unix::fs::symlink(&secret, dir.join("way-out")).unwrap();
    let roots = dir.display().to_string();
    let (app, _) = test_app_with_state(
        db,
        &[
            ("HOMY_STORAGE_ROOTS", &roots),
            ("HOMY_ALLOW_SIGNUP", "true"),
        ],
    );
    let t = owner(&app).await;
    let uri = "/api/storage/server-folders";

    let top = send(&app, "GET", uri, Some(&t), None).await;
    assert_eq!(top.status, 200, "{:?}", top.json);
    assert_eq!(folder_names(&top.json), [roots.as_str()]);

    // The link out of the allowed folders isn't shown, and can't be followed.
    let r = send(&app, "GET", &format!("{uri}?path={roots}"), Some(&t), None).await;
    assert_eq!(folder_names(&r.json), ["nas"]);
    let nas = format!("{roots}/nas");
    assert_eq!(r.json["folders"][0]["path"], nas.as_str());
    for path in [
        format!("{roots}/way-out"),
        format!("{roots}/nas/../.."),
        "/".to_string(),
    ] {
        let r = send(&app, "GET", &format!("{uri}?path={path}"), Some(&t), None).await;
        assert_eq!(r.status, 400, "{path}: {:?}", r.json);
    }

    let make =
        async |path: String| send(&app, "POST", uri, Some(&t), Some(json!({"path": path}))).await;
    let r = make(format!("{nas}/homy")).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["crumbs"].as_array().unwrap().len(), 3);
    assert!(dir.join("nas/homy").is_dir());
    assert_eq!(make(format!("{roots}/way-out/new")).await.status, 400);
    assert!(!secret.join("new").exists());

    // An owner who isn't an installation admin.
    let other = register(&app, "other@example.com", None).await;
    let token = other.json["token"].as_str().unwrap();
    assert_eq!(send(&app, "GET", uri, Some(token), None).await.status, 403);
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(secret);
}
