use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use image::{ImageBuffer, Rgb};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::path::{Path, PathBuf};

fn temp_root() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("homy-import-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn png(w: u32, h: u32) -> Vec<u8> {
    let img: ImageBuffer<Rgb<u8>, _> = ImageBuffer::from_pixel(w, h, Rgb([200, 120, 40]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

async fn get_raw(app: &Router, token: &str, uri: &str) -> (u16, Vec<u8>) {
    let req = Request::get(uri)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let (s, _, b) = send_raw(app, req).await;
    (s, b)
}

async fn photos(app: &Router, t: &str) -> Vec<Value> {
    let r = send(app, "GET", "/api/photos", Some(t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["items"].as_array().unwrap().clone()
}

async fn scan(app: &Router, state: &homy_api::state::AppState, t: &str, id: &str) -> Value {
    let r = send(
        app,
        "POST",
        &format!("/api/storage/imports/{id}/scan"),
        Some(t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    drain(state, 100).await;
    let list = send(app, "GET", "/api/storage/imports", Some(t), None).await;
    let import = list
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .unwrap()
        .clone();
    // The scan ran, rather than still waiting behind other jobs.
    assert_eq!(import["status"], "ok", "scan didn't run: {import}");
    import
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn photo_folders_are_indexed_in_place(db: PgPool) {
    let dir = temp_root();
    let roots = dir.display().to_string();
    let (app, state) = test_app_with_state(db.clone(), &[("HOMY_STORAGE_ROOTS", &roots)]);
    let t = owner(&app).await;

    let a = png(40, 30);
    write(&dir.join("photo/2019/a.png"), &a);
    write(&dir.join("photo/2019/summer/b.png"), &png(30, 40));
    write(&dir.join("photo/2019/@eaDir/a.png/thumb.png"), &png(4, 4));
    write(&dir.join("photo/2019/notes.txt"), b"not a photo");

    let r = send(
        &app,
        "POST",
        "/api/storage/locations",
        Some(&t),
        Some(json!({"name": "NAS", "settings": {"kind": "folder", "path": roots}})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let nas = r.json["id"].as_str().unwrap().to_string();

    // Homy's own folder on the storage can't be imported.
    let r = send(
        &app,
        "POST",
        &format!("/api/storage/locations/{nas}/imports"),
        Some(&t),
        Some(json!({"path": "Homy/shared", "target": "photos"})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);

    let r = send(
        &app,
        "POST",
        &format!("/api/storage/locations/{nas}/imports"),
        Some(&t),
        Some(json!({"path": "/photo/", "target": "photos"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["path"], "photo");
    assert_eq!(r.json["status"], "queued");
    let import = r.json["id"].as_str().unwrap().to_string();
    let again = send(
        &app,
        "POST",
        &format!("/api/storage/locations/{nas}/imports"),
        Some(&t),
        Some(json!({"path": "photo", "target": "photos"})),
    )
    .await;
    assert_eq!(again.status, 409);
    drain(&state, 100).await;

    let list = photos(&app, &t).await;
    assert_eq!(list.len(), 2, "{list:?}");
    assert!(list.iter().all(|p| p["status"] == "ready"), "{list:?}");
    let imp = send(&app, "GET", "/api/storage/imports", Some(&t), None).await;
    assert_eq!(imp.json[0]["status"], "ok", "{:?}", imp.json);
    assert_eq!(imp.json[0]["files"], 2);
    // Not moved, not copied: the originals stay, read from where they are.
    assert_eq!(std::fs::read(dir.join("photo/2019/a.png")).unwrap(), a);
    let pa = list.iter().find(|p| p["filename"] == "a.png").unwrap();
    let (s, body) = get_raw(
        &app,
        &t,
        &format!("/api/photos/{}/file", pa["id"].as_str().unwrap()),
    )
    .await;
    assert_eq!((s, body == a), (200, true));
    assert!(!dir.join("Homy/shared/Photos").exists());
    // The storage's own count is Homy's files only.
    let o = send(&app, "GET", "/api/storage", Some(&t), None).await;
    assert_eq!(o.json["locations"][0]["files"], 0);

    // A new file appears on the next scan; a changed one is processed again.
    write(&dir.join("photo/2020/c.png"), &png(20, 20));
    write(&dir.join("photo/2019/a.png"), &png(80, 60));
    let i = scan(&app, &state, &t, &import).await;
    assert_eq!(i["files"], 3);
    let list = photos(&app, &t).await;
    assert_eq!(list.len(), 3);
    let pa = list.iter().find(|p| p["filename"] == "a.png").unwrap();
    assert_eq!(
        (pa["width"].as_i64(), pa["status"].as_str()),
        (Some(80), Some("ready"))
    );

    // Deleted in Homy: hidden, the file stays, and a rescan doesn't bring it back.
    let pc = list.iter().find(|p| p["filename"] == "c.png").unwrap();
    let r = send(
        &app,
        "DELETE",
        &format!("/api/photos/{}", pc["id"].as_str().unwrap()),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);
    drain(&state, 50).await;
    assert!(dir.join("photo/2020/c.png").exists());
    scan(&app, &state, &t, &import).await;
    assert_eq!(photos(&app, &t).await.len(), 2);

    // Gone from the storage: gone from Homy.
    std::fs::remove_file(dir.join("photo/2019/summer/b.png")).unwrap();
    let i = scan(&app, &state, &t, &import).await;
    assert_eq!(i["files"], 1);
    assert_eq!(photos(&app, &t).await.len(), 1);

    // A folder that suddenly lists empty (an unmounted share) keeps its items.
    std::fs::rename(dir.join("photo"), dir.join("photo-away")).unwrap();
    std::fs::create_dir_all(dir.join("photo")).unwrap();
    let i = scan(&app, &state, &t, &import).await;
    assert_eq!(i["files"], 1);
    assert!(i["last_error"].as_str().unwrap().contains("empty"));
    std::fs::remove_dir_all(dir.join("photo")).unwrap();
    std::fs::rename(dir.join("photo-away"), dir.join("photo")).unwrap();

    // The storage can't go while a folder of it is imported; removing the import takes the items
    // out of Homy and leaves the files.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/storage/locations/{nas}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/storage/imports/{import}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);
    drain(&state, 50).await;
    assert!(photos(&app, &t).await.is_empty());
    assert!(dir.join("photo/2019/a.png").exists());
    assert!(dir.join("photo/2020/c.png").exists());
    let r = send(
        &app,
        "DELETE",
        &format!("/api/storage/locations/{nas}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn document_folders_keep_their_structure(db: PgPool) {
    let dir = temp_root();
    let roots = dir.display().to_string();
    let (app, state) = test_app_with_state(db.clone(), &[("HOMY_STORAGE_ROOTS", &roots)]);
    let t = owner(&app).await;
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str()).await;
    let (ana_token, ana_id) = (
        ana.json["token"].as_str().unwrap().to_string(),
        ana.json["user"]["id"].as_str().unwrap().to_string(),
    );

    write(&dir.join("scans/Taxes/2025 return.txt"), b"tax return text");
    write(&dir.join("scans/letter.txt"), b"a letter");
    write(&dir.join("scans/.DS_Store"), b"junk");

    let r = send(
        &app,
        "POST",
        "/api/storage/locations",
        Some(&t),
        Some(json!({"name": "NAS", "settings": {"kind": "folder", "path": roots}})),
    )
    .await;
    let nas = r.json["id"].as_str().unwrap().to_string();

    // Only the owner manages imports.
    let r = send(
        &app,
        "POST",
        &format!("/api/storage/locations/{nas}/imports"),
        Some(&ana_token),
        Some(json!({"path": "scans", "target": "documents"})),
    )
    .await;
    assert_eq!(r.status, 403);

    // Into Ana's space.
    let r = send(
        &app,
        "POST",
        &format!("/api/storage/locations/{nas}/imports"),
        Some(&t),
        Some(json!({"path": "scans", "target": "documents", "owner_id": ana_id})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["owner_name"], "ana");
    let import = r.json["id"].as_str().unwrap().to_string();
    drain(&state, 100).await;

    // The owner doesn't see Ana's documents; Ana sees them under the same folders.
    let r = send(&app, "GET", "/api/documents", Some(&t), None).await;
    assert_eq!(r.json["items"].as_array().unwrap().len(), 0, "{:?}", r.json);
    let r = send(&app, "GET", "/api/documents", Some(&ana_token), None).await;
    let docs = r.json["items"].as_array().unwrap().clone();
    let mut titles: Vec<&str> = docs.iter().map(|d| d["title"].as_str().unwrap()).collect();
    titles.sort();
    assert_eq!(titles, vec!["2025 return", "letter"]);
    assert!(docs.iter().all(|d| d["status"] == "indexed"), "{docs:?}");
    let tree = send(
        &app,
        "GET",
        "/api/files/tree?path=ana/Documents/scans/Taxes",
        Some(&ana_token),
        None,
    )
    .await;
    assert_eq!(tree.status, 200, "{:?}", tree.json);
    assert_eq!(tree.json["files"][0]["name"], "2025 return.txt");
    assert_eq!(tree.json["files"][0]["storage"], "NAS");
    let r = send(
        &app,
        "GET",
        "/api/documents?q=return",
        Some(&ana_token),
        None,
    )
    .await;
    assert_eq!(r.json["items"].as_array().unwrap().len(), 1, "{:?}", r.json);

    // With "delete files too", deleting the document deletes the file on the storage.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/storage/imports/{import}"),
        Some(&t),
        Some(json!({"delete_files": true})),
    )
    .await;
    assert_eq!(r.json["delete_files"], true);
    let letter = docs.iter().find(|d| d["title"] == "letter").unwrap();
    let r = send(
        &app,
        "DELETE",
        &format!("/api/documents/{}", letter["id"].as_str().unwrap()),
        Some(&ana_token),
        None,
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);
    drain(&state, 50).await;
    assert!(!dir.join("scans/letter.txt").exists());
    assert!(dir.join("scans/Taxes/2025 return.txt").exists());
}

fn names(listing: &Value) -> Vec<&str> {
    let folders = listing["folders"].as_array().unwrap();
    folders
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_owner_browses_a_storage_one_level_at_a_time(db: PgPool) {
    let dir = temp_root();
    let roots = dir.display().to_string();
    let (app, _) = test_app_with_state(
        db.clone(),
        &[
            ("HOMY_STORAGE_ROOTS", &roots),
            ("HOMY_ALLOW_SIGNUP", "true"),
        ],
    );
    let t = owner(&app).await;
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str()).await;
    let ana = ana.json["token"].as_str().unwrap().to_string();
    let stranger = register(&app, "stranger@example.com", None).await;

    write(&dir.join("photo/2019 été/deep/a.png"), b"a");
    write(&dir.join("photo/b.png"), b"b");
    write(&dir.join("photo/.DS_Store"), b"x");
    write(&dir.join("photo/@eaDir/thumb.png"), b"x");
    write(&dir.join("Homy/shared/x.txt"), b"x");
    let r = send(
        &app,
        "POST",
        "/api/storage/locations",
        Some(&t),
        Some(json!({"name": "NAS", "settings": {"kind": "folder", "path": roots}})),
    )
    .await;
    let nas = r.json["id"].as_str().unwrap().to_string();
    let uri = format!("/api/storage/locations/{nas}/folders");

    let top = send(&app, "GET", &uri, Some(&t), None).await;
    assert_eq!(top.status, 200, "{:?}", top.json);
    assert_eq!(names(&top.json), ["Homy", "photo"]);
    assert_eq!(top.json["folders"][0]["homy"], true);
    assert_eq!(top.json["folders"][1]["homy"], false);

    let photo = send(&app, "GET", &format!("{uri}?path=photo"), Some(&t), None).await;
    assert_eq!(names(&photo.json), ["2019 été"]);
    assert_eq!(photo.json["folders"][0]["path"], "photo/2019 été");
    assert_eq!(photo.json["files"], 1);
    assert_eq!(
        photo.json["crumbs"],
        json!([{"name": "photo", "path": "photo"}])
    );

    let status = async |token: &str, path: &str| {
        send(
            &app,
            "GET",
            &format!("{uri}?path={path}"),
            Some(token),
            None,
        )
        .await
        .status
    };
    assert_eq!(status(&t, "photo/../..").await, 400);
    assert_eq!(status(&t, "nowhere").await, 404);
    assert_eq!(status(&ana, "photo").await, 403);
    let token = stranger.json["token"].as_str().unwrap();
    assert_eq!(status(token, "photo").await, 404);
    let _ = std::fs::remove_dir_all(dir);
}
