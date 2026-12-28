//! Editing pictures: what comes out, what stays, and who may (in Photos, only who added the photo).
use crate::common;
use crate::files_ops::put;
use crate::files_view::get_raw;
use crate::guests::join;
use crate::photo_sync::{add, check, device, sha, upload};
use crate::photos::{exif_block, multipart};
use axum::Router;
use common::*;
use image::{ImageBuffer, ImageEncoder, Rgb};
use serde_json::{Value, json};
use sqlx::PgPool;

/// A picture with a red left half and a blue right half, taken in July 2024.
fn halves(w: u32, h: u32) -> Vec<u8> {
    let img: ImageBuffer<Rgb<u8>, _> = ImageBuffer::from_fn(w, h, |x, _| {
        if x < w / 2 {
            Rgb([220, 20, 20])
        } else {
            Rgb([20, 20, 220])
        }
    });
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95);
    enc.set_exif_metadata(exif_block("2024:07:14 18:30:00", 1))
        .unwrap();
    enc.write_image(&img, w, h, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

async fn photo(app: &Router, t: &str, space: &str) -> Value {
    let (st, v) = multipart(
        app,
        t,
        "/api/photos",
        "beach.jpg",
        "image/jpeg",
        &halves(80, 40),
        &[("space", space)],
    )
    .await;
    assert_eq!(st, 201, "{v:?}");
    v
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}

async fn post(app: &Router, t: &str, uri: &str, body: Value) -> (u16, Value) {
    let r = send(app, "POST", uri, Some(t), Some(body)).await;
    (r.status, r.json)
}

async fn get(app: &Router, t: &str, uri: &str) -> (u16, Value) {
    let r = send(app, "GET", uri, Some(t), None).await;
    (r.status, r.json)
}

/// The left half: only red is left.
fn left_half() -> Value {
    json!({"crop": {"x": 0.0, "y": 0.0, "width": 0.5, "height": 1.0}})
}

/// The size of a picture and the color of its middle.
fn look(bytes: &[u8]) -> ((u32, u32), [u8; 3]) {
    let i = image::load_from_memory(bytes).unwrap().to_rgb8();
    let size = (i.width(), i.height());
    (size, i.get_pixel(size.0 / 2, size.1 / 2).0)
}

fn is_red([r, g, b]: [u8; 3]) -> bool {
    r > 180 && g < 70 && b < 70
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_photo_is_cropped_and_can_come_back(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let mom = owner(&app).await;
    let p = photo(&app, &mom, "family").await;
    drain(&state, 100).await;
    let uri = format!("/api/photos/{}", s(&p["id"]));
    let (_, before) = get(&app, &mom, &uri).await;
    let (_, _, original) = get_raw(&app, &mom, &format!("{uri}/file?download=true")).await;

    let (st, saved) = post(
        &app,
        &mom,
        &format!("{uri}/picture"),
        json!({"base": before["file_id"], "edit": left_half()}),
    )
    .await;
    assert_eq!(st, 200, "{saved:?}");
    drain(&state, 100).await;
    let (_, after) = get(&app, &mom, &uri).await;
    assert_eq!(after["file_id"], saved["file_id"]);
    assert_eq!(after["status"], "ready");
    assert_eq!(
        (&after["width"], &after["height"]),
        (&json!(40), &json!(40))
    );
    assert_eq!(after["taken_at"], before["taken_at"], "still from that day");
    let (_, _, file) = get_raw(&app, &mom, &format!("{uri}/file")).await;
    let (size, color) = look(&file);
    assert_eq!(size, (40, 40));
    assert!(is_red(color), "{color:?}");
    // The thumbnail is of the new picture.
    let (_, _, thumb) = get_raw(&app, &mom, &format!("{uri}/thumbnail")).await;
    let ((w, h), color) = look(&thumb);
    assert!(w == h && is_red(color), "{w}x{h} {color:?}");

    // An edit made on the picture that was there before is refused.
    let (st, v) = post(
        &app,
        &mom,
        &format!("{uri}/picture"),
        json!({"base": before["file_id"], "edit": {"turns": 1}}),
    )
    .await;
    assert_eq!((st, s(&v["error"]["code"])), (409, "changed"));
    // So is one that makes no sense.
    let (st, _) = post(
        &app,
        &mom,
        &format!("{uri}/picture"),
        json!({"edit": {"angle": 90.0}}),
    )
    .await;
    assert_eq!(st, 400);

    // The first picture is kept, byte for byte, and comes back.
    let (_, v) = get(&app, &mom, &format!("{uri}/versions")).await;
    assert_eq!(v["earlier"].as_array().unwrap().len(), 1, "{v:?}");
    assert_eq!(v["earlier"][0]["is_original"], true);
    let version = format!("{uri}/versions/{}", s(&v["earlier"][0]["id"]));
    let (_, _, kept) = get_raw(&app, &mom, &format!("{version}/content")).await;
    assert!(kept == original);
    let (st, _) = post(&app, &mom, &format!("{version}/restore"), json!({})).await;
    assert_eq!(st, 200);
    drain(&state, 100).await;
    let (_, back) = get(&app, &mom, &uri).await;
    assert_eq!((&back["width"], &back["height"]), (&json!(80), &json!(40)));

    // Deleted with all its files.
    let r = send(&app, "DELETE", &uri, Some(&mom), None).await;
    assert!(r.status < 300, "{:?}", r.json);
    drain(&state, 100).await;
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM files")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn only_who_added_a_photo_edits_it(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let mom = owner(&app).await;
    let (dad, _) = join(&app, &mom, "dad@example.com", json!({"role": "member"})).await;
    let (admin, _) = join(&app, &mom, "aunt@example.com", json!({"role": "admin"})).await;
    let p = photo(&app, &dad, "family").await;
    drain(&state, 100).await;
    let uri = format!("/api/photos/{}", s(&p["id"]));
    let edit = json!({"edit": left_half()});
    let (st, v) = post(&app, &dad, &format!("{uri}/picture"), edit.clone()).await;
    assert_eq!(st, 200, "{v:?}");
    let (_, v) = get(&app, &dad, &format!("{uri}/versions")).await;
    let version = format!("{uri}/versions/{}", s(&v["earlier"][0]["id"]));

    // The household's owner and its admin see the photo, but neither edit it nor see what was cut.
    for other in [&mom, &admin] {
        assert_eq!(get(&app, other, &uri).await.0, 200);
        let (st, _) = post(&app, other, &format!("{uri}/picture"), edit.clone()).await;
        assert_eq!(st, 403);
        let copy = json!({"edit": left_half(), "copy_as": "mine.jpg"});
        let (st, _) = post(&app, other, &format!("{uri}/picture"), copy).await;
        assert_eq!(st, 403);
        assert_eq!(get(&app, other, &format!("{uri}/versions")).await.0, 403);
        let (st, _, _) = get_raw(&app, other, &format!("{version}/content")).await;
        assert_eq!(st, 403);
        let (st, _) = post(&app, other, &format!("{version}/restore"), json!({})).await;
        assert_eq!(st, 403);
    }

    // The Trash and back: it is still Dad's to edit.
    let mut path = "shared/Photos".to_string();
    let path = loop {
        // Photos are filed by year, then by month.
        let at = path.replace('/', "%2F").replace(' ', "%20");
        let (_, tree) = get(&app, &dad, &format!("/api/files/tree?path={at}")).await;
        if let Some(file) = tree["files"][0]["path"].as_str() {
            break file.to_string();
        }
        path = format!("{path}/{}", s(&tree["folders"][0]["name"]));
    };
    let (st, v) = post(&app, &dad, "/api/files/delete", json!({"paths": [path]})).await;
    assert_eq!(st, 200, "{v:?}");
    let ids = v["done"][0]["trash_ids"].clone();
    let (st, v) = post(&app, &dad, "/api/files/trash/restore", json!({"ids": ids})).await;
    assert_eq!(st, 200, "{v:?}");
    drain(&state, 100).await;
    let (_, all) = get(&app, &dad, "/api/photos").await;
    let again = &all["items"][0];
    assert_eq!(again["created_by"], p["created_by"]);
    let uri = format!("/api/photos/{}/versions", s(&again["id"]));
    assert_eq!(get(&app, &mom, &uri).await.0, 403);
    let (st, v) = get(&app, &dad, &uri).await;
    assert_eq!(st, 200);
    assert_eq!(v["earlier"].as_array().unwrap().len(), 1, "{v:?}");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_live_photo_is_only_edited_as_a_copy(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let mom = owner(&app).await;
    let p = photo(&app, &mom, "mine").await;
    drain(&state, 100).await;
    let uri = format!("/api/photos/{}", s(&p["id"]));
    sqlx::query("UPDATE photos SET kind = 'live'")
        .execute(&db)
        .await
        .unwrap();
    let (st, _) = post(
        &app,
        &mom,
        &format!("{uri}/picture"),
        json!({"edit": left_half()}),
    )
    .await;
    assert_eq!(st, 400);
    let (st, v) = post(
        &app,
        &mom,
        &format!("{uri}/picture"),
        json!({"edit": left_half(), "copy_as": "beach (copy).jpg"}),
    )
    .await;
    assert_eq!((st, &v), (200, &Value::Null));
    drain(&state, 100).await;
    let (_, before) = get(&app, &mom, &uri).await;
    let (_, all) = get(&app, &mom, "/api/photos").await;
    let copy = all["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] != p["id"])
        .unwrap();
    assert_eq!(copy["kind"], "photo");
    assert_eq!(copy["filename"], "beach (copy).jpg");
    assert_eq!(copy["space_id"], before["space_id"]);
    assert_eq!(copy["taken_at"], before["taken_at"]);
    assert_eq!((&copy["width"], &before["width"]), (&json!(40), &json!(80)));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_phone_does_not_send_an_edited_photo_again(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let mom = owner(&app).await;
    let phone = device(&app, &mom, "Pixel").await;
    let bytes = halves(80, 40);
    let up = upload(&app, &mom, "IMG_1.JPG", &bytes, &sha(&bytes)).await;
    let (st, first) = add(
        &app,
        &mom,
        &phone,
        json!({"upload_id": up, "local_id": "A1"}),
    )
    .await;
    assert_eq!(st, 201, "{first:?}");
    drain(&state, 100).await;
    let uri = format!("/api/photos/{}/picture", s(&first["photo_id"]));
    let (st, v) = post(&app, &mom, &uri, json!({"edit": left_half()})).await;
    assert_eq!(st, 200, "{v:?}");
    drain(&state, 100).await;

    // The phone still finds it, and so does a second one that holds the same photo.
    let asset = json!([{"local_id": "A1", "sha256": sha(&bytes)}]);
    for dev in [phone, device(&app, &mom, "iPad").await] {
        let states = check(&app, &mom, &dev, asset.clone()).await;
        assert_ne!(states[0]["status"], "new", "{states:?}");
        assert_eq!(states[0]["photo_id"], first["photo_id"]);
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn pictures_of_files_and_documents_are_edited_too(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let mom = owner(&app).await;
    let (dad, dad_id) = join(&app, &mom, "dad@example.com", json!({"role": "member"})).await;
    let (_, house) = post(
        &app,
        &mom,
        "/api/spaces",
        json!({"name": "House", "members": [{"user_id": dad_id, "role": "read"}]}),
    )
    .await;

    // In Files: turned in place, then a copy beside it.
    put(
        &app,
        &mom,
        "shared/Files",
        "plan.jpg",
        &halves(80, 40),
        "ask",
    )
    .await;
    let (_, tree) = get(&app, &mom, "/api/files/tree?path=shared%2FFiles").await;
    let f = &tree["files"][0];
    let uri = format!("/api/files/items/{}/picture", s(&f["item_id"]));
    let (st, v) = post(
        &app,
        &mom,
        &uri,
        json!({"base": f["id"], "edit": {"turns": 1}}),
    )
    .await;
    assert_eq!(st, 200, "{v:?}");
    let (st, _) = post(
        &app,
        &mom,
        &uri,
        json!({"base": f["id"], "edit": {"turns": 1}}),
    )
    .await;
    assert_eq!(st, 409);
    let (st, _) = post(
        &app,
        &mom,
        &format!("{uri}?folder=shared%2FFiles"),
        json!({"edit": {"flip": true}, "copy_as": "plan (copy).jpg"}),
    )
    .await;
    assert_eq!(st, 200);
    let (_, tree) = get(&app, &mom, "/api/files/tree?path=shared%2FFiles").await;
    let names: Vec<&str> = tree["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| s(&f["name"]))
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names.contains(&"plan (copy).jpg"));

    // In Documents: who only reads the space can't.
    let (st, d) = multipart(
        &app,
        &mom,
        "/api/documents",
        "receipt.jpg",
        "image/jpeg",
        &halves(80, 40),
        &[("space", s(&house["id"]))],
    )
    .await;
    assert_eq!(st, 201, "{d:?}");
    drain(&state, 100).await;
    let uri = format!("/api/documents/{}", s(&d["id"]));
    let edit = json!({"edit": left_half()});
    let (st, _) = post(&app, &dad, &format!("{uri}/picture"), edit.clone()).await;
    assert_eq!(st, 403);
    let (st, v) = post(&app, &mom, &format!("{uri}/picture"), edit).await;
    assert_eq!(st, 200, "{v:?}");
    let (_, _, bytes) = get_raw(&app, &dad, &format!("{uri}/file")).await;
    assert_eq!(look(&bytes).0, (40, 40));

    // Text isn't a picture.
    put(&app, &mom, "shared/Files", "a.txt", b"hello", "ask").await;
    let (_, tree) = get(&app, &mom, "/api/files/tree?path=shared%2FFiles").await;
    let text = tree["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "a.txt")
        .unwrap();
    let uri = format!("/api/files/items/{}/picture", s(&text["item_id"]));
    let (st, _) = post(&app, &mom, &uri, json!({"edit": {"turns": 1}})).await;
    assert_eq!(st, 400);
}
