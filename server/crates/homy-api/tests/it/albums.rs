use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use image::{ImageBuffer, ImageEncoder, Rgb};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::path::{Path, PathBuf};

fn temp_root() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("homy-albums-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A little-endian TIFF block with a DateTime, as cameras write it.
fn exif_date(date: &str) -> Vec<u8> {
    let mut t = b"II".to_vec();
    t.extend(42u16.to_le_bytes());
    t.extend(8u32.to_le_bytes());
    t.extend(1u16.to_le_bytes());
    t.extend(0x0132u16.to_le_bytes());
    t.extend(2u16.to_le_bytes());
    t.extend(20u32.to_le_bytes());
    t.extend(26u32.to_le_bytes());
    t.extend(0u32.to_le_bytes());
    t.extend(date.as_bytes());
    t.push(0);
    t
}

fn jpeg(date: &str) -> Vec<u8> {
    let img: ImageBuffer<Rgb<u8>, _> = ImageBuffer::from_pixel(64, 48, Rgb([40, 120, 200]));
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new(&mut out);
    enc.set_exif_metadata(exif_date(date)).unwrap();
    enc.write_image(&img, 64, 48, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

async fn upload(app: &Router, token: &str, name: &str, bytes: &[u8], space: &str) -> String {
    let b = "homyboundary";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\n{space}\r\n--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: image/jpeg\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
    body.extend(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post("/api/photos")
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(status, 201, "{v:?}");
    v["id"].as_str().unwrap().to_string()
}

async fn album(app: &Router, t: &str, name: &str, parent: Option<&str>, space: &str) -> String {
    let r = send(
        app,
        "POST",
        "/api/albums",
        Some(t),
        Some(json!({"name": name, "parent_id": parent, "space": space})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["id"].as_str().unwrap().to_string()
}

async fn albums(app: &Router, t: &str) -> Vec<Value> {
    let r = send(app, "GET", "/api/albums", Some(t), None).await;
    assert_eq!(r.status, 200);
    r.json.as_array().unwrap().clone()
}

fn named<'a>(list: &'a [Value], name: &str) -> &'a Value {
    list.iter()
        .find(|a| a["name"] == name)
        .unwrap_or_else(|| panic!("no album {name} in {list:?}"))
}

async fn photo_storage(app: &Router, t: &str, dir: &Path) {
    let r = send(
        app,
        "POST",
        "/api/storage/locations",
        Some(t),
        Some(json!({"name": "NAS", "settings": {"kind": "folder", "path": dir.display().to_string()}})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let nas = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        app,
        "PUT",
        "/api/storage/routes",
        Some(t),
        Some(json!({"routes": [{"target": "photos", "location_id": nas}], "move_existing": true})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

async fn file(app: &Router, t: &str, photos: &[&str], album: Option<&str>, pattern: Option<&str>) {
    let r = send(
        app,
        "POST",
        "/api/photos/file",
        Some(t),
        Some(json!({"photo_ids": photos, "album_id": album, "pattern": pattern})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["filed"], photos.len());
}

fn files_under(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p.strip_prefix(dir).unwrap().display().to_string());
            }
        }
    }
    out.retain(|p| !p.contains(".homy"));
    out.sort();
    out
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn albums_nest_and_photos_are_filed_by_date(db: PgPool) {
    let dir = temp_root();
    let roots = dir.display().to_string();
    let (app, state) = test_app_with_state(db, &[("HOMY_STORAGE_ROOTS", &roots)]);
    let t = owner(&app).await;
    photo_storage(&app, &t, &dir).await;

    let trips = album(&app, &t, "Trips", None, "family").await;
    let sub = album(&app, &t, "Lisbon", Some(&trips), "family").await;
    let list = albums(&app, &t).await;
    assert_eq!(named(&list, "Trips")["album_count"], 1);
    assert_eq!(named(&list, "Lisbon")["parent_id"], trips.as_str());

    // An album can't move inside itself, or below its own sub-album.
    for parent in [&trips, &sub] {
        let r = send(
            &app,
            "PATCH",
            &format!("/api/albums/{trips}"),
            Some(&t),
            Some(json!({"parent_id": parent})),
        )
        .await;
        assert_eq!(r.status, 400, "{:?}", r.json);
    }
    let r = send(
        &app,
        "POST",
        "/api/photos/file",
        Some(&t),
        Some(json!({"photo_ids": [], "album_id": trips, "pattern": "%week"})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);

    // Filed while still being processed: the sub-albums wait for the EXIF date.
    let beach = upload(
        &app,
        &t,
        "beach.jpg",
        &jpeg("2024:07:14 18:30:00"),
        "family",
    )
    .await;
    let snow = upload(&app, &t, "snow.jpg", &jpeg("2025:01:03 09:00:00"), "family").await;
    file(
        &app,
        &t,
        &[&beach, &snow],
        Some(&trips),
        Some("%year/%month"),
    )
    .await;
    drain(&state, 100).await;

    let list = albums(&app, &t).await;
    let y2024 = named(&list, "2024");
    assert_eq!(y2024["parent_id"], trips.as_str());
    let july = named(&list, "07");
    assert_eq!(july["parent_id"], y2024["id"]);
    assert_eq!(july["photo_count"], 1);
    assert_eq!(named(&list, "Trips")["photo_count"], 0);
    assert_eq!(named(&list, "Trips")["album_count"], 3);
    assert!(named(&list, "Trips")["cover_id"].is_string());

    // An album's photos, with its sub-albums' or without.
    let r = send(
        &app,
        "GET",
        &format!("/api/photos?album_id={trips}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["total"], 0);
    let r = send(
        &app,
        "GET",
        &format!("/api/photos?album_id={trips}&nested=true"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["total"], 2, "{:?}", r.json);
    assert_eq!(
        r.json["items"][0]["home_album_id"],
        named(&list, "01")["id"]
    );

    assert_eq!(
        files_under(&dir),
        [
            "Homy/shared/Photos/Trips/2024/07/beach.jpg",
            "Homy/shared/Photos/Trips/2025/01/snow.jpg",
        ]
    );
    let tree = send(
        &app,
        "GET",
        "/api/files/tree?path=shared/Photos/Trips",
        Some(&t),
        None,
    )
    .await;
    let names: Vec<_> = tree.json["folders"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap().to_string())
        .collect();
    // Sub-albums by date, newest first, then the others (empty ones too).
    assert_eq!(names, ["2025", "2024", "Lisbon"]);

    // Renaming an album moves its folder; filing again uses the same sub-albums.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/albums/{trips}"),
        Some(&t),
        Some(json!({"name": "Voyages"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let again = upload(&app, &t, "pier.jpg", &jpeg("2024:07:20 12:00:00"), "family").await;
    drain(&state, 100).await;
    file(&app, &t, &[&again], Some(&trips), Some("%year/%month")).await;
    drain(&state, 100).await;
    assert_eq!(named(&albums(&app, &t).await, "07")["photo_count"], 2);
    assert_eq!(
        files_under(&dir),
        [
            "Homy/shared/Photos/Voyages/2024/07/beach.jpg",
            "Homy/shared/Photos/Voyages/2024/07/pier.jpg",
            "Homy/shared/Photos/Voyages/2025/01/snow.jpg",
        ]
    );

    // Deleting an album moves what was filed in it up to its parent.
    let july = named(&albums(&app, &t).await, "07")["id"]
        .as_str()
        .unwrap()
        .to_string();
    let r = send(
        &app,
        "DELETE",
        &format!("/api/albums/{july}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    drain(&state, 100).await;
    assert_eq!(named(&albums(&app, &t).await, "2024")["photo_count"], 2);

    // Out of its album, a photo goes back to the date folders.
    file(&app, &t, &[&snow], None, None).await;
    drain(&state, 100).await;
    assert_eq!(
        files_under(&dir),
        [
            "Homy/shared/Photos/2025/01/snow.jpg",
            "Homy/shared/Photos/Voyages/2024/beach.jpg",
            "Homy/shared/Photos/Voyages/2024/pier.jpg",
        ]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn private_albums_stay_private(db: PgPool) {
    let dir = temp_root();
    let roots = dir.display().to_string();
    let (app, state) = test_app_with_state(db, &[("HOMY_STORAGE_ROOTS", &roots)]);
    let t = owner(&app).await;
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str())
        .await
        .json["token"]
        .as_str()
        .unwrap()
        .to_string();
    photo_storage(&app, &t, &dir).await;

    // Ana's private sub-album in a Family album.
    let family = album(&app, &t, "Holidays", None, "family").await;
    let secret = album(&app, &ana, "Surprise", Some(&family), "mine").await;
    assert_eq!(named(&albums(&app, &t).await, "Holidays")["album_count"], 0);
    assert_eq!(
        named(&albums(&app, &ana).await, "Holidays")["album_count"],
        1
    );

    // Others can't see it, or file into it.
    let mine = upload(&app, &t, "cake.jpg", &jpeg("2026:12:01 10:00:00"), "family").await;
    let r = send(
        &app,
        "POST",
        "/api/photos/file",
        Some(&t),
        Some(json!({"photo_ids": [mine], "album_id": secret})),
    )
    .await;
    assert_eq!(r.status, 404);

    // A Family photo in Ana's private album keeps a date folder: the storage never shows her
    // album's name in the Family's space. Her own photos follow the album.
    let hers = upload(&app, &ana, "gift.jpg", &jpeg("2026:12:02 10:00:00"), "mine").await;
    drain(&state, 100).await;
    file(&app, &ana, &[&mine, &hers], Some(&secret), None).await;
    drain(&state, 100).await;
    let files = files_under(&dir);
    assert!(
        files.contains(&"Homy/shared/Photos/2026/12/cake.jpg".to_string()),
        "{files:?}"
    );
    assert!(
        files
            .iter()
            .any(|f| !f.starts_with("Homy/shared/")
                && f.ends_with("/Photos/Holidays/Surprise/gift.jpg")),
        "{files:?}"
    );
    std::fs::remove_dir_all(dir).unwrap();
}
