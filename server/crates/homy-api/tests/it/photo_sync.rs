use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use image::{ImageBuffer, ImageEncoder, Rgb};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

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

fn jpeg(date: &str, shade: u8) -> Vec<u8> {
    let img: ImageBuffer<Rgb<u8>, _> = ImageBuffer::from_pixel(64, 48, Rgb([40, shade, 200]));
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new(&mut out);
    enc.set_exif_metadata(exif_date(date)).unwrap();
    enc.write_image(&img, 64, 48, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

pub(crate) fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

async fn join(app: &Router, owner: &str, email: &str, invite: Value) -> String {
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(owner),
        Some(invite),
    )
    .await;
    assert_eq!(inv.status, 201, "{:?}", inv.json);
    let r = register(app, email, inv.json["code"].as_str()).await;
    r.json["token"].as_str().unwrap().to_string()
}

pub(crate) async fn device(app: &Router, t: &str, name: &str) -> String {
    let r = send(
        app,
        "POST",
        "/api/devices",
        Some(t),
        Some(json!({"name": name, "platform": "ios", "app_version": "1.0"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["id"].as_str().unwrap().to_string()
}

async fn chunk(app: &Router, t: &str, id: &str, offset: usize, bytes: &[u8]) -> (u16, Value) {
    let req = Request::patch(format!("/api/uploads/{id}"))
        .header("authorization", format!("Bearer {t}"))
        .header("upload-offset", offset.to_string())
        .header("content-type", "application/octet-stream")
        .body(Body::from(bytes.to_vec()))
        .unwrap();
    let (status, _, body) = send_raw(app, req).await;
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

/// Open an upload for `bytes` with this SHA-256 and send it in one chunk.
pub(crate) async fn upload(
    app: &Router,
    t: &str,
    name: &str,
    bytes: &[u8],
    sha256: &str,
) -> String {
    let r = send(
        app,
        "POST",
        "/api/uploads",
        Some(t),
        Some(json!({"filename": name, "size": bytes.len(), "sha256": sha256})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let id = r.json["id"].as_str().unwrap().to_string();
    let (status, body) = chunk(app, t, &id, 0, bytes).await;
    assert_eq!(status, 200, "{body:?}");
    id
}

pub(crate) async fn check(app: &Router, t: &str, dev: &str, assets: Value) -> Vec<Value> {
    let r = send(
        app,
        "POST",
        &format!("/api/devices/{dev}/assets/check"),
        Some(t),
        Some(json!({ "assets": assets })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["items"].as_array().unwrap().clone()
}

pub(crate) async fn add(app: &Router, t: &str, dev: &str, asset: Value) -> (u16, Value) {
    let r = send(
        app,
        "POST",
        &format!("/api/devices/{dev}/assets"),
        Some(t),
        Some(asset),
    )
    .await;
    (r.status, r.json)
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn resumable_upload_files_by_folder_rule(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let dev = device(&app, &t, "Ana's iPhone").await;
    let phone = send(
        &app,
        "POST",
        "/api/albums",
        Some(&t),
        Some(json!({"name": "Phone", "space": "family"})),
    )
    .await
    .json["id"]
        .as_str()
        .unwrap()
        .to_string();

    // The camera roll goes to Phone › year; screenshots aren't backed up.
    let r = send(
        &app,
        "PUT",
        &format!("/api/devices/{dev}/folders"),
        Some(&t),
        Some(json!([
            {"folder_id": "cam", "name": "Camera", "enabled": true, "album_id": phone,
             "space": "family", "pattern": "%year", "item_count": 2},
            {"folder_id": "shots", "name": "Screenshots", "enabled": false, "album_id": null,
             "space": "mine", "pattern": null, "item_count": 1},
        ])),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json[0]["space"], "family");
    let r = send(
        &app,
        "PUT",
        &format!("/api/devices/{dev}/folders"),
        Some(&t),
        Some(
            json!([{"folder_id": "x", "name": "X", "enabled": true, "album_id": null,
                     "space": "mine", "pattern": "%year", "item_count": null}]),
        ),
    )
    .await;
    assert_eq!(r.status, 400, "a pattern needs an album");

    let photo = jpeg("2024:06:02 10:00:00", 120);
    let hash = sha(&photo);
    let states = check(&app, &t, &dev, json!([{"local_id": "A1", "sha256": hash}])).await;
    assert_eq!(states[0]["status"], "new");

    // Sent in two chunks, with a lost answer and a wrong offset on the way.
    let r = send(
        &app,
        "POST",
        "/api/uploads",
        Some(&t),
        Some(json!({"filename": "IMG_0001.JPG", "size": photo.len(), "sha256": hash})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["offset"], 0);
    let up = r.json["id"].as_str().unwrap().to_string();
    let half = photo.len() / 2;
    let (status, body) = chunk(&app, &t, &up, 0, &photo[..half]).await;
    assert_eq!((status, body["offset"].as_u64()), (200, Some(half as u64)));
    let (status, _) = chunk(&app, &t, &up, 0, &photo[..half]).await;
    assert_eq!(status, 200, "a chunk sent again is accepted");
    let (status, _) = chunk(&app, &t, &up, half + 3, &photo[half + 3..]).await;
    assert_eq!(status, 409);
    let r = send(&app, "GET", &format!("/api/uploads/{up}"), Some(&t), None).await;
    assert_eq!(r.json["offset"].as_u64(), Some(half as u64));
    let (status, _) = chunk(&app, &t, &up, half, &photo[half..]).await;
    assert_eq!(status, 200);

    let (status, st) = add(
        &app,
        &t,
        &dev,
        json!({"upload_id": up, "local_id": "A1", "folder_id": "cam",
               "taken_at": "2024-06-02T10:00:00Z"}),
    )
    .await;
    assert_eq!(status, 201, "{st:?}");
    assert_eq!(st["status"], "backed_up");
    let photo_id = st["photo_id"].as_str().unwrap().to_string();
    let r = send(&app, "GET", &format!("/api/uploads/{up}"), Some(&t), None).await;
    assert_eq!(r.status, 404, "the upload is used up");

    // Filed in Phone › 2024, in the Family space.
    drain(&state, 20).await;
    let p = send(
        &app,
        "GET",
        &format!("/api/photos/{photo_id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(owner_of(&app, &t, &p.json).await, Value::Null);
    let albums = send(&app, "GET", "/api/albums", Some(&t), None).await.json;
    let year = albums
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == "2024")
        .expect("year album");
    assert_eq!(year["parent_id"].as_str(), Some(phone.as_str()));
    assert_eq!(p.json["home_album_id"], year["id"]);

    // Homy now has it: checked again, listed as safe to free, counted on the device.
    let states = check(&app, &t, &dev, json!([{"local_id": "A1", "sha256": hash}])).await;
    assert_eq!(states[0]["status"], "backed_up");
    let other = sha(b"edited");
    let states = check(&app, &t, &dev, json!([{"local_id": "A1", "sha256": other}])).await;
    assert_eq!(states[0]["status"], "changed");
    let free = send(
        &app,
        "GET",
        &format!("/api/devices/{dev}/backed-up"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(free.json["total"], 1);
    assert_eq!(free.json["items"][0]["local_id"], "A1");
    let free = send(
        &app,
        "GET",
        &format!("/api/devices/{dev}/backed-up?before=2024-01-01T00:00:00Z"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(free.json["total"], 0, "taken after that date");
    let d = send(
        &app,
        "PATCH",
        &format!("/api/devices/{dev}"),
        Some(&t),
        Some(json!({"pending": 0, "failed": 0, "synced": true,
                    "settings": {"charging_only": true}})),
    )
    .await;
    assert_eq!(d.status, 200, "{:?}", d.json);
    assert_eq!(d.json["backed_up"], 1);
    assert!(d.json["last_sync"].is_string());
    assert_eq!(d.json["settings"]["charging_only"], true);
    assert_eq!(d.json["settings"]["wifi_only"], true);

    // Deleted on Homy: not sent again, and not freed.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/photos/{photo_id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);
    let states = check(&app, &t, &dev, json!([{"local_id": "A1", "sha256": hash}])).await;
    assert_eq!(states[0]["status"], "deleted");
    let free = send(
        &app,
        "GET",
        &format!("/api/devices/{dev}/backed-up"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(free.json["total"], 0);

    // An unfinished upload expires and is thrown away.
    let r = send(
        &app,
        "POST",
        "/api/uploads",
        Some(&t),
        Some(json!({"filename": "late.jpg", "size": 10, "sha256": sha(b"late")})),
    )
    .await;
    let late = r.json["id"].as_str().unwrap().to_string();
    sqlx::query("UPDATE uploads SET expires_at = now() - interval '1 minute'")
        .execute(&state.db)
        .await
        .unwrap();
    let purged = homy_core::uploads::purge_expired(&state.db, &state.storage)
        .await
        .unwrap();
    assert_eq!(purged, 1);
    let r = send(&app, "GET", &format!("/api/uploads/{late}"), Some(&t), None).await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn checks_content_and_sorts_smartly(db: PgPool) {
    let (app, _state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let dev = device(&app, &t, "Pixel").await;

    // A file that doesn't match its SHA-256 is refused, and the upload is gone.
    let photo = jpeg("2026:12:01 10:00:00", 10);
    let up = upload(&app, &t, "IMG_1.JPG", &photo, &sha(b"something else")).await;
    let (status, body) = add(&app, &t, &dev, json!({"upload_id": up, "local_id": "B1"})).await;
    assert_eq!(status, 400, "{body:?}");
    let r = send(&app, "GET", &format!("/api/uploads/{up}"), Some(&t), None).await;
    assert_eq!(r.status, 404);

    // The same photo from a second phone is a duplicate, not a second copy.
    let up = upload(&app, &t, "IMG_1.JPG", &photo, &sha(&photo)).await;
    let (status, first) = add(&app, &t, &dev, json!({"upload_id": up, "local_id": "B1"})).await;
    assert_eq!(status, 201, "{first:?}");
    let ipad = device(&app, &t, "iPad").await;
    let states = check(
        &app,
        &t,
        &ipad,
        json!([{"local_id": "X9", "sha256": sha(&photo)}, {"local_id": "X10", "sha256": sha(b"new")}]),
    )
    .await;
    assert_eq!(states[0]["status"], "duplicate");
    assert_eq!(states[0]["photo_id"], first["photo_id"]);
    assert_eq!(states[1]["status"], "new");
    let up = upload(&app, &t, "IMG_1.JPG", &photo, &sha(&photo)).await;
    let (_, again) = add(&app, &t, &ipad, json!({"upload_id": up, "local_id": "X11"})).await;
    assert_eq!(again["status"], "duplicate");
    let all = send(&app, "GET", "/api/photos", Some(&t), None).await;
    assert_eq!(all.json["total"], 1);

    // A Live Photo's video joins its still.
    let up = upload(&app, &t, "IMG_1.MOV", b"motion", &sha(b"motion")).await;
    let (status, live) = add(
        &app,
        &t,
        &dev,
        json!({"upload_id": up, "local_id": "B1/motion", "version": "motion", "motion_of": "B1"}),
    )
    .await;
    assert_eq!(status, 201, "{live:?}");
    assert_eq!(live["photo_id"], first["photo_id"]);
    let p = send(
        &app,
        "GET",
        &format!("/api/photos/{}", first["photo_id"].as_str().unwrap()),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(p.json["kind"], "live");

    // Smart sorting: screenshots to a private Screenshots album, documents to the Inbox.
    let shot = jpeg("2026:12:02 10:00:00", 60);
    let up = upload(&app, &t, "shot.png", &shot, &sha(&shot)).await;
    let (_, st) = add(
        &app,
        &t,
        &dev,
        json!({"upload_id": up, "local_id": "S1", "sort": "screenshot"}),
    )
    .await;
    let p = send(
        &app,
        "GET",
        &format!("/api/photos/{}", st["photo_id"].as_str().unwrap()),
        Some(&t),
        None,
    )
    .await;
    assert!(
        owner_of(&app, &t, &p.json).await.is_string(),
        "screenshots are private"
    );
    let albums = send(&app, "GET", "/api/albums", Some(&t), None).await.json;
    let shots = albums
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == "Screenshots")
        .expect("Screenshots album");
    assert_eq!(p.json["home_album_id"], shots["id"]);

    let receipt = jpeg("2026:12:03 10:00:00", 90);
    let up = upload(&app, &t, "receipt.jpg", &receipt, &sha(&receipt)).await;
    let (status, st) = add(
        &app,
        &t,
        &dev,
        json!({"upload_id": up, "local_id": "R1", "sort": "document"}),
    )
    .await;
    assert_eq!(status, 201, "{st:?}");
    assert!(st["inbox_item_id"].is_string());
    assert_eq!(st["photo_id"], Value::Null);
    let states = check(
        &app,
        &t,
        &dev,
        json!([{"local_id": "R1", "sha256": sha(&receipt)}]),
    )
    .await;
    assert_eq!(states[0]["status"], "backed_up");

    // With smart sorting off, a document is a photo like any other.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/devices/{dev}"),
        Some(&t),
        Some(json!({"settings": {"smart_sort": false}})),
    )
    .await;
    assert_eq!(r.status, 200);
    let note = jpeg("2026:12:04 10:00:00", 140);
    let up = upload(&app, &t, "note.jpg", &note, &sha(&note)).await;
    let (_, st) = add(
        &app,
        &t,
        &dev,
        json!({"upload_id": up, "local_id": "N1", "sort": "document"}),
    )
    .await;
    assert!(st["photo_id"].is_string());

    // Freed on the phone: forgotten, the photo stays.
    let r = send(
        &app,
        "POST",
        &format!("/api/devices/{dev}/assets/forget"),
        Some(&t),
        Some(json!({"local_ids": ["N1"]})),
    )
    .await;
    assert_eq!(r.status, 204);
    let states = check(
        &app,
        &t,
        &dev,
        json!([{"local_id": "N1", "sha256": sha(&note)}]),
    )
    .await;
    assert_eq!(states[0]["status"], "duplicate");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn devices_and_uploads_are_private(db: PgPool) {
    let (app, _state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let ana = join(&app, &t, "ana@example.com", json!({"role": "member"})).await;
    let guest = join(
        &app,
        &t,
        "gil@example.com",
        json!({"role": "member", "profile": "guest"}),
    )
    .await;
    let dev = device(&app, &t, "Owner's phone").await;

    // Ana sees none of the owner's devices or uploads.
    let r = send(&app, "GET", "/api/devices", Some(&ana), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 0);
    for (method, uri) in [
        ("GET", format!("/api/devices/{dev}")),
        ("DELETE", format!("/api/devices/{dev}")),
        ("GET", format!("/api/devices/{dev}/folders")),
        ("GET", format!("/api/devices/{dev}/backed-up")),
    ] {
        let r = send(&app, method, &uri, Some(&ana), None).await;
        assert_eq!(r.status, 404, "{method} {uri}");
    }
    let photo = jpeg("2026:12:01 10:00:00", 30);
    let up = upload(&app, &t, "a.jpg", &photo, &sha(&photo)).await;
    let r = send(&app, "GET", &format!("/api/uploads/{up}"), Some(&ana), None).await;
    assert_eq!(r.status, 404);
    let ana_dev = device(&app, &ana, "Ana's phone").await;
    let (status, _) = add(
        &app,
        &ana,
        &ana_dev,
        json!({"upload_id": up, "local_id": "Z"}),
    )
    .await;
    assert_eq!(status, 404, "someone else's upload");

    // A rule can't point at an album Ana can't see.
    let secret = send(
        &app,
        "POST",
        "/api/albums",
        Some(&t),
        Some(json!({"name": "Secret", "space": "mine"})),
    )
    .await
    .json["id"]
        .clone();
    let r = send(
        &app,
        "PUT",
        &format!("/api/devices/{ana_dev}/folders"),
        Some(&ana),
        Some(
            json!([{"folder_id": "cam", "name": "Camera", "enabled": true,
                     "album_id": secret, "space": "mine", "pattern": null,
                     "item_count": null}]),
        ),
    )
    .await;
    assert_eq!(r.status, 404, "{:?}", r.json);

    // The owner's private photo isn't a duplicate for Ana.
    let r = send(
        &app,
        "PUT",
        &format!("/api/devices/{dev}/folders"),
        Some(&t),
        Some(
            json!([{"folder_id": "cam", "name": "Camera", "enabled": true,
                     "album_id": null, "space": "mine", "pattern": null,
                     "item_count": null}]),
        ),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let (status, _) = add(
        &app,
        &t,
        &dev,
        json!({"upload_id": up, "local_id": "P", "folder_id": "cam"}),
    )
    .await;
    assert_eq!(status, 201);
    let states = check(
        &app,
        &ana,
        &ana_dev,
        json!([{"local_id": "Q", "sha256": sha(&photo)}]),
    )
    .await;
    assert_eq!(states[0]["status"], "new");

    // Guests have no devices or uploads.
    for (method, uri, body) in [
        ("GET", "/api/devices", None),
        (
            "POST",
            "/api/uploads",
            Some(json!({"filename": "a.jpg", "size": 3, "sha256": sha(b"abc")})),
        ),
    ] {
        let r = send(&app, method, uri, Some(&guest), body).await;
        assert!([403, 404].contains(&r.status), "{uri}: {}", r.status);
    }

    // An upload larger than allowed is refused up front.
    let r = send(
        &app,
        "POST",
        "/api/uploads",
        Some(&t),
        Some(json!({"filename": "huge.jpg", "size": 999_000_000_000i64, "sha256": sha(b"x")})),
    )
    .await;
    assert_eq!(r.status, 400);

    // Forgetting a device keeps its photos.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/devices/{dev}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let all = send(&app, "GET", "/api/photos", Some(&t), None).await;
    assert_eq!(all.json["total"], 1);
}

/// PUT the rest of an upload from `offset`; `cut` stops the request with an error after the bytes.
async fn rest(
    app: &Router,
    t: &str,
    id: &str,
    offset: usize,
    bytes: &[u8],
    cut: bool,
) -> (u16, Value) {
    let parts: Vec<Result<Vec<u8>, std::io::Error>> = bytes
        .chunks(1024 * 1024)
        .map(|c| Ok(c.to_vec()))
        .chain(cut.then(|| Err(std::io::Error::other("connection lost"))))
        .collect();
    let req = Request::put(format!("/api/uploads/{id}/rest"))
        .header("authorization", format!("Bearer {t}"))
        .header("upload-offset", offset.to_string())
        .header("content-type", "application/octet-stream")
        .body(Body::from_stream(futures::stream::iter(parts)))
        .unwrap();
    let (status, _, body) = send_raw(app, req).await;
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_whole_file_streams_in_one_request_and_resumes(db: PgPool) {
    let (app, _state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let dev = device(&app, &t, "iPhone").await;
    // Larger than a chunk: iOS sends it from a background session, in one request.
    let bytes: Vec<u8> = (0..20 * 1024 * 1024u32).map(|i| (i % 251) as u8).collect();
    let r = send(
        &app,
        "POST",
        "/api/uploads",
        Some(&t),
        Some(json!({"filename": "IMG_0100.MOV", "size": bytes.len(), "sha256": sha(&bytes)})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let id = r.json["id"].as_str().unwrap().to_string();

    // Not ahead of the upload.
    let (s, _) = rest(&app, &t, &id, 10, &bytes[10..], false).await;
    assert_eq!(s, 409);
    // The connection drops after 17 MB: what arrived is kept.
    let (s, _) = rest(&app, &t, &id, 0, &bytes[..17 * 1024 * 1024], true).await;
    assert_eq!(s, 400);
    let r = send(&app, "GET", &format!("/api/uploads/{id}"), Some(&t), None).await;
    assert_eq!(r.json["offset"], 17 * 1024 * 1024);
    // iOS starts the request again from the beginning: the bytes already there are skipped.
    let (s, body) = rest(&app, &t, &id, 0, &bytes, false).await;
    assert_eq!(s, 200, "{body:?}");
    assert_eq!(body["offset"], bytes.len());
    // More than the file: refused.
    let (s, _) = rest(&app, &t, &id, bytes.len(), b"extra", false).await;
    assert_eq!(s, 400);

    let (s, body) = add(
        &app,
        &t,
        &dev,
        json!({"upload_id": id, "local_id": "V1", "folder_id": "camera"}),
    )
    .await;
    assert_eq!(s, 201, "{body:?}");
}
