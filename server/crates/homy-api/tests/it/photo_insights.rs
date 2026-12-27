//! Photo intelligence: faces with a (fake) local model grouped into people, provider tags and
//! captions, places from GPS, events, near-duplicates, search, and who sees what.

use crate::common;
use axum::{Router, body::Body, http::Request, routing::post};
use common::*;
use homy_api::state::AppState;
use image::{ImageBuffer, ImageEncoder, Rgb};
use serde_json::{Value, json};
use sqlx::PgPool;

const ORANGE: [u8; 3] = [220, 140, 60];
const BLUE: [u8; 3] = [60, 140, 220];

/// An app whose model catalog is the end-to-end tests' (fake face models), with its own data
/// folder so models download apart from other tests.
fn app_with_models(db: PgPool) -> (Router, AppState) {
    let catalog = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../e2e/fixtures/models/catalog.json");
    let data = std::env::temp_dir().join(format!("homy-insights-{}", uuid::Uuid::new_v4()));
    test_app_with_state(
        db,
        &[
            ("HOMY_MODEL_CATALOG", catalog.to_str().unwrap()),
            ("HOMY_DATA_DIR", data.to_str().unwrap()),
        ],
    )
}

fn jpeg(rgb: [u8; 3], exif: Option<Vec<u8>>) -> Vec<u8> {
    let (w, h) = (200, 150);
    let img: ImageBuffer<Rgb<u8>, _> = ImageBuffer::from_pixel(w, h, Rgb(rgb));
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new(&mut out);
    if let Some(e) = exif {
        enc.set_exif_metadata(e).unwrap();
    }
    enc.write_image(&img, w, h, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

/// A TIFF block with only GPS: Geneva (46°12'15.84" N, 6°8'35.52" E).
fn geneva() -> Vec<u8> {
    let mut t = b"II".to_vec();
    t.extend(42u16.to_le_bytes());
    t.extend(8u32.to_le_bytes());
    t.extend(1u16.to_le_bytes());
    t.extend(0x8825u16.to_le_bytes());
    t.extend(4u16.to_le_bytes());
    t.extend(1u32.to_le_bytes());
    t.extend(26u32.to_le_bytes());
    t.extend(0u32.to_le_bytes());
    t.extend(4u16.to_le_bytes());
    for (tag, kind, count, value) in [
        (1u16, 2u16, 2u32, u32::from_le_bytes([b'N', 0, 0, 0])),
        (2, 5, 3, 80),
        (3, 2, 2, u32::from_le_bytes([b'E', 0, 0, 0])),
        (4, 5, 3, 104),
    ] {
        t.extend(tag.to_le_bytes());
        t.extend(kind.to_le_bytes());
        t.extend(count.to_le_bytes());
        t.extend(value.to_le_bytes());
    }
    t.extend(0u32.to_le_bytes());
    for (n, d) in [
        (46u32, 1u32),
        (12, 1),
        (1584, 100),
        (6, 1),
        (8, 1),
        (3552, 100),
    ] {
        t.extend(n.to_le_bytes());
        t.extend(d.to_le_bytes());
    }
    t
}

async fn upload(app: &Router, token: &str, bytes: &[u8], name: &str, space: &str) -> String {
    let b = "homyboundary";
    // An empty space leaves the choice to the server.
    let space_part = match space {
        "" => String::new(),
        s => format!("--{b}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\n{s}\r\n"),
    };
    let mut body = format!(
        "{space_part}--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
         Content-Type: image/jpeg\r\n\r\n"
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

async fn member(app: &Router, owner: &str, email: &str) -> String {
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(owner),
        Some(json!({"role": "member"})),
    )
    .await;
    let r = register(app, email, inv.json["code"].as_str()).await;
    r.json["token"].as_str().unwrap().to_string()
}

/// Download the fake face models (the owner is the installation's admin) and use them.
async fn use_test_faces(app: &Router, token: &str) {
    use_faces(app, token, "test-faces").await;
}

/// Download a fake face model, `test-faces` or `test-faces-2`, and use it.
async fn use_faces(app: &Router, token: &str, model: &str) {
    let r = send(
        app,
        "PUT",
        &format!("/api/instance/models/{model}"),
        Some(token),
        None,
    )
    .await;
    assert_eq!(r.status, 202, "{:?}", r.json);
    for _ in 0..100 {
        let r = send(app, "GET", "/api/instance/models", Some(token), None).await;
        let m = r.json["models"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == model)
            .unwrap()
            .clone();
        if m["status"] == "ready" {
            break;
        }
        assert_ne!(m["status"], "failed", "{m:?}");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let r = send(
        app,
        "PUT",
        "/api/ai/capabilities/faces",
        Some(token),
        Some(json!({"source": "local", "model_id": model})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

fn ids(page: &Value) -> Vec<String> {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn faces_become_people_members_name_and_merge(db: PgPool) {
    let (app, state) = app_with_models(db);
    let owner = owner(&app).await;
    let ana = member(&app, &owner, "ana@example.com").await;
    use_test_faces(&app, &owner).await;

    let o1 = upload(&app, &owner, &jpeg(ORANGE, None), "o1.jpg", "family").await;
    let o2 = upload(
        &app,
        &owner,
        &jpeg([222, 142, 62], None),
        "o2.jpg",
        "family",
    )
    .await;
    let b1 = upload(&app, &owner, &jpeg(BLUE, None), "b1.jpg", "family").await;
    // Ana's own photo of the blue person: only she sees it.
    let b2 = upload(&app, &ana, &jpeg([62, 142, 222], None), "b2.jpg", "mine").await;
    drain(&state, 100).await;

    // Two people, each from two photos; the owner can't see Ana's private photo.
    let r = send(&app, "GET", "/api/photos/people", Some(&owner), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let people = r.json.as_array().unwrap().clone();
    assert_eq!(people.len(), 2, "{people:?}");
    let count = |id: &str, list: &[Value]| {
        list.iter()
            .find(|p| p["id"] == id)
            .map(|p| p["photos"].as_i64().unwrap())
    };
    let orange = people
        .iter()
        .find(|p| p["cover_photo_id"] == o1.as_str() || p["cover_photo_id"] == o2.as_str())
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let blue = people.iter().find(|p| p["id"] != orange.as_str()).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(count(&orange, &people), Some(2));
    assert_eq!(count(&blue, &people), Some(1));
    let r = send(&app, "GET", "/api/photos/people", Some(&ana), None).await;
    assert_eq!(count(&blue, r.json.as_array().unwrap()), Some(2));
    // The cover box is the face, inside the photo.
    let cover = people[0]["cover_box"].as_array().unwrap();
    assert_eq!(cover.len(), 4);
    assert!(
        cover
            .iter()
            .all(|x| (0.0..=1.0).contains(&x.as_f64().unwrap()))
    );

    // A member names the orange person; search finds them by name and by id.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/photos/people/{orange}"),
        Some(&ana),
        Some(json!({"name": "Léa"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["name"], "Léa");
    let r = send(
        &app,
        "GET",
        "/api/photos/search?q=l%C3%A9a",
        Some(&owner),
        None,
    )
    .await;
    let mut found = ids(&r.json);
    found.sort();
    let mut want = vec![o1.clone(), o2.clone()];
    want.sort();
    assert_eq!(found, want);
    let r = send(
        &app,
        "GET",
        &format!("/api/photos/search?person_id={blue}"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.json["total"], 2);

    // The faces of a photo, with their person.
    let r = send(
        &app,
        "GET",
        &format!("/api/photos/{o1}/details"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let face = r.json["faces"][0].clone();
    assert_eq!(face["person_name"], "Léa");
    // Ana's private photo is hers alone.
    let r = send(
        &app,
        "GET",
        &format!("/api/photos/{b2}/details"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.status, 404);

    // The same person twice: merge blue into Léa.
    let r = send(
        &app,
        "POST",
        &format!("/api/photos/people/{blue}/merge"),
        Some(&owner),
        Some(json!({"into": orange})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["photos"], 3);
    let r = send(&app, "GET", "/api/photos/people", Some(&ana), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 1);
    assert_eq!(r.json[0]["photos"], 4);

    // A face that is no one known leaves the person; a hidden face isn't counted.
    let blue_face = send(
        &app,
        "GET",
        &format!("/api/photos/{b1}/details"),
        Some(&owner),
        None,
    )
    .await
    .json["faces"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let r = send(
        &app,
        "PATCH",
        &format!("/api/photos/faces/{blue_face}"),
        Some(&owner),
        Some(json!({"unassign": true})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["person_id"], Value::Null);
    let face_id = face["id"].as_str().unwrap();
    let r = send(
        &app,
        "PATCH",
        &format!("/api/photos/faces/{face_id}"),
        Some(&owner),
        Some(json!({"hidden": true})),
    )
    .await;
    assert_eq!(r.json["hidden"], true);
    let r = send(&app, "GET", "/api/photos/people", Some(&owner), None).await;
    assert_eq!(r.json[0]["photos"], 1);

    // Hiding a person keeps them out of the list unless asked.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/photos/people/{orange}"),
        Some(&owner),
        Some(json!({"hidden": true})),
    )
    .await;
    assert_eq!(r.status, 200);
    let r = send(&app, "GET", "/api/photos/people", Some(&owner), None).await;
    assert!(r.json.as_array().unwrap().is_empty());
    let r = send(
        &app,
        "GET",
        "/api/photos/people?hidden=true",
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.json.as_array().unwrap().len(), 1);

    // Analysis status, then only the owner deletes all face data.
    let r = send(&app, "GET", "/api/photos/analysis", Some(&ana), None).await;
    assert_eq!(r.json["on"], json!(["photo_documents", "faces"]));
    assert_eq!(r.json["total"], 4);
    assert_eq!(r.json["analysed"], 4);
    assert_eq!(r.json["faces"], 4);
    let r = send(&app, "DELETE", "/api/photos/faces", Some(&ana), None).await;
    assert_eq!(r.status, 403);
    let r = send(&app, "DELETE", "/api/photos/faces", Some(&owner), None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["faces"], 4);
    let r = send(
        &app,
        "GET",
        "/api/photos/people?hidden=true",
        Some(&owner),
        None,
    )
    .await;
    assert!(r.json.as_array().unwrap().is_empty());
    let r = send(&app, "GET", "/api/photos/analysis", Some(&owner), None).await;
    assert_eq!(r.json["analysed"], 0);
}

/// A fake Ollama that describes every photo with `description`.
async fn describer(description: Value) -> String {
    let content = description.to_string();
    let app =
        Router::new().route(
            "/api/chat",
            post(move || {
                let content = content.clone();
                async move {
                    axum::Json(json!({"message": {"content": content}, "done_reason": "stop"}))
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_provider_tags_and_describes_photos_and_search_finds_them(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let url = describer(json!({
        "tags": ["dog", "beach", "dragon"],
        "caption": "A dog running on the beach at sunset.",
        "document": "none"
    }))
    .await;
    let r = send(
        &app,
        "POST",
        "/api/ai/providers",
        Some(&owner),
        Some(json!({"kind": "ollama", "base_url": url, "model": "test"})),
    )
    .await;
    let provider = r.json["id"].as_str().unwrap().to_string();
    // Photos already there are analysed when the owner chooses.
    let dog = upload(
        &app,
        &owner,
        &jpeg(ORANGE, Some(geneva())),
        "dog.jpg",
        "family",
    )
    .await;
    drain(&state, 50).await;
    let r = send(
        &app,
        "GET",
        &format!("/api/photos/{dog}/details"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.json["tags"], json!([]));
    for cap in ["photo_vision", "photo_captions"] {
        let r = send(
            &app,
            "PUT",
            &format!("/api/ai/capabilities/{cap}"),
            Some(&owner),
            Some(json!({"source": "provider", "provider_id": provider})),
        )
        .await;
        assert_eq!(r.status, 200, "{:?}", r.json);
    }
    drain(&state, 50).await;

    let r = send(
        &app,
        "GET",
        &format!("/api/photos/{dog}/details"),
        Some(&owner),
        None,
    )
    .await;
    // Labels outside the vocabulary are dropped.
    assert_eq!(r.json["tags"], json!(["beach", "dog"]));
    let r = send(
        &app,
        "GET",
        &format!("/api/photos/{dog}"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.json["caption"], "A dog running on the beach at sunset.");
    assert_eq!(r.json["document_kind"], Value::Null);
    assert_eq!(r.json["place_city"], "Geneva");
    assert_eq!(r.json["place_country"], "Switzerland");

    // Search by tag (in French too), by caption words, by place, and with no match.
    for q in ["dog", "chien", "plage", "running", "geneva", "Switzerland"] {
        let r = send(
            &app,
            "GET",
            &format!("/api/photos/search?q={q}"),
            Some(&owner),
            None,
        )
        .await;
        assert_eq!(ids(&r.json), vec![dog.clone()], "{q}");
    }
    let r = send(&app, "GET", "/api/photos/search?q=cat", Some(&owner), None).await;
    assert_eq!(r.json["total"], 0);
    let r = send(
        &app,
        "GET",
        "/api/photos/search?place=Geneva&kind=photo",
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.json["total"], 1);
    let r = send(
        &app,
        "GET",
        "/api/photos/search?documents=true",
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.json["total"], 0);
    let r = send(
        &app,
        "GET",
        "/api/photos/search?kind=sculpture",
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.status, 400);

    // Places.
    let r = send(&app, "GET", "/api/photos/places", Some(&owner), None).await;
    assert_eq!(r.json[0]["city"], "Geneva");
    assert_eq!(r.json[0]["photos"], 1);
    assert_eq!(r.json[0]["cover_photo_id"], dog.as_str());

    // The provider's calls count in the household's AI usage.
    let calls: i32 =
        sqlx::query_scalar("SELECT sum(calls)::int FROM ai_usage WHERE kind = 'photos'")
            .fetch_one(&state.db)
            .await
            .unwrap();
    assert_eq!(calls, 1);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn events_and_near_duplicates(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let ana = member(&app, &owner, "ana@example.com").await;
    // Without any AI, photos still get their hash: the same picture twice is a duplicate.
    let a = upload(&app, &owner, &jpeg(ORANGE, None), "a.jpg", "family").await;
    let b = upload(&app, &owner, &jpeg(ORANGE, None), "b.jpg", "family").await;
    let c = upload(&app, &owner, &jpeg(BLUE, None), "c.jpg", "family").await;
    let private = upload(&app, &ana, &jpeg(BLUE, None), "d.jpg", "mine").await;
    drain(&state, 50).await;

    let r = send(&app, "GET", "/api/photos/duplicates", Some(&owner), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let groups = r.json.as_array().unwrap();
    // c and Ana's private copy look alike, but the owner only sees c.
    assert_eq!(groups.len(), 1, "{groups:?}");
    let mut found: Vec<&str> = groups[0]["photos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    found.sort();
    let mut want = vec![a.as_str(), b.as_str()];
    want.sort();
    assert_eq!(found, want);
    let r = send(&app, "GET", "/api/photos/duplicates", Some(&ana), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 2);

    // The four photos, taken together, make one event; the owner's has three.
    let r = send(&app, "GET", "/api/photos/events", Some(&ana), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 1);
    assert_eq!(r.json[0]["photos"], 4);
    let r = send(&app, "GET", "/api/photos/events", Some(&owner), None).await;
    let event = r.json[0].clone();
    assert_eq!(event["photos"], 3);
    assert_eq!(event["cover_photo_ids"].as_array().unwrap().len(), 3);
    // Opening an event is a search over its time.
    let start = event["start"].as_str().unwrap().replace('+', "%2B");
    let end = chrono::DateTime::parse_from_rfc3339(event["end"].as_str().unwrap()).unwrap()
        + chrono::Duration::seconds(1);
    let r = send(
        &app,
        "GET",
        &format!(
            "/api/photos/search?from={start}&to={}",
            end.to_rfc3339().replace('+', "%2B")
        ),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.json["total"], 3, "{:?}", r.json);
    assert!(!ids(&r.json).contains(&private));
    let _ = c;

    // Only an admin starts analysing the library again.
    let r = send(&app, "POST", "/api/photos/analysis", Some(&ana), None).await;
    assert_eq!(r.status, 403);
    let r = send(&app, "POST", "/api/photos/analysis", Some(&owner), None).await;
    assert_eq!(r.status, 202);
    assert_eq!(r.json["analysed"], 4);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_phone_photo_of_a_receipt_goes_to_the_inbox(db: PgPool) {
    use sha2::{Digest, Sha256};
    let (app, state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let url = describer(json!({"document": "receipt"})).await;
    let r = send(
        &app,
        "POST",
        "/api/ai/providers",
        Some(&owner),
        Some(json!({"kind": "ollama", "base_url": url, "model": "test"})),
    )
    .await;
    let provider = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "PUT",
        "/api/ai/capabilities/photo_vision",
        Some(&owner),
        Some(json!({"source": "provider", "provider_id": provider})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);

    // A photo uploaded in the app stays a photo, marked as a receipt.
    let kept = upload(&app, &owner, &jpeg(BLUE, None), "kept.jpg", "family").await;
    // One backed up from a phone with smart sorting moves to the Inbox.
    let r = send(
        &app,
        "POST",
        "/api/devices",
        Some(&owner),
        Some(json!({"name": "Pixel", "platform": "android", "app_version": "1.0"})),
    )
    .await;
    let dev = r.json["id"].as_str().unwrap().to_string();
    let bytes = jpeg(ORANGE, None);
    let r = send(
        &app,
        "POST",
        "/api/uploads",
        Some(&owner),
        Some(json!({"filename": "IMG_2.JPG", "size": bytes.len(),
                    "sha256": format!("{:x}", Sha256::digest(&bytes))})),
    )
    .await;
    let up = r.json["id"].as_str().unwrap().to_string();
    let req = Request::patch(format!("/api/uploads/{up}"))
        .header("authorization", format!("Bearer {owner}"))
        .header("upload-offset", "0")
        .header("content-type", "application/octet-stream")
        .body(Body::from(bytes.clone()))
        .unwrap();
    assert_eq!(send_raw(&app, req).await.0, 200);
    let r = send(
        &app,
        "POST",
        &format!("/api/devices/{dev}/assets"),
        Some(&owner),
        Some(json!({"upload_id": up, "local_id": "R1"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let phone = r.json["photo_id"].as_str().unwrap().to_string();
    drain(&state, 50).await;

    let r = send(
        &app,
        "GET",
        &format!("/api/photos/{kept}"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.json["document_kind"], "receipt");
    let r = send(
        &app,
        "GET",
        &format!("/api/photos/{phone}"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    let r = send(
        &app,
        "POST",
        &format!("/api/devices/{dev}/assets/check"),
        Some(&owner),
        Some(json!({"assets": [{"local_id": "R1", "sha256": format!("{:x}", Sha256::digest(&bytes))}]})),
    )
    .await;
    assert_eq!(r.json["items"][0]["status"], "backed_up", "{:?}", r.json);
    let item = r.json["items"][0]["inbox_item_id"]
        .as_str()
        .unwrap()
        .to_string();
    let r = send(
        &app,
        "GET",
        &format!("/api/inbox/{item}"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["note"], "From Pixel");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn household_photo_settings_shape_analysis_and_views(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let ana = member(&app, &owner, "ana@example.com").await;
    let url = describer(json!({
        "tags": ["dog"],
        "caption": "A dog in Geneva.",
        "document": "none"
    }))
    .await;
    let r = send(
        &app,
        "POST",
        "/api/ai/providers",
        Some(&owner),
        Some(json!({"kind": "ollama", "base_url": url, "model": "test"})),
    )
    .await;
    let provider = r.json["id"].as_str().unwrap().to_string();
    for cap in ["photo_vision", "photo_captions"] {
        let r = send(
            &app,
            "PUT",
            &format!("/api/ai/capabilities/{cap}"),
            Some(&owner),
            Some(json!({"source": "provider", "provider_id": provider})),
        )
        .await;
        assert_eq!(r.status, 200, "{:?}", r.json);
    }

    // Everyone reads the settings, with their defaults; only admins change them.
    let r = send(&app, "GET", "/api/photos/settings", Some(&ana), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["analysis"], true);
    assert_eq!(r.json["events"]["min_photos"], 3);
    let mut settings = r.json.clone();
    let r = send(
        &app,
        "PUT",
        "/api/photos/settings",
        Some(&ana),
        Some(settings.clone()),
    )
    .await;
    assert_eq!(r.status, 403);
    settings["events"]["min_photos"] = json!(1);
    let r = send(
        &app,
        "PUT",
        "/api/photos/settings",
        Some(&owner),
        Some(settings.clone()),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);

    settings["descriptions"] = json!(false);
    settings["places"] = json!(false);
    settings["duplicates"] = json!(false);
    settings["events"] = json!({"on": true, "min_photos": 2, "max_gap_hours": 8});
    settings["people_managers"] = json!("admins");
    settings["default_space"] = json!("family");
    let r = send(
        &app,
        "PUT",
        "/api/photos/settings",
        Some(&owner),
        Some(settings.clone()),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);

    // Without a space, photos go where the household says; no description, no town.
    let a = upload(&app, &owner, &jpeg(ORANGE, Some(geneva())), "a.jpg", "").await;
    let _b = upload(&app, &owner, &jpeg(ORANGE, Some(geneva())), "b.jpg", "").await;
    drain(&state, 50).await;
    let photo = send(&app, "GET", &format!("/api/photos/{a}"), Some(&owner), None).await;
    assert!(
        owner_of(&app, &owner, &photo.json).await.is_null(),
        "{:?}",
        photo.json
    );
    assert_eq!(photo.json["caption"], Value::Null);
    assert_eq!(photo.json["place_city"], Value::Null);
    let details = send(
        &app,
        "GET",
        &format!("/api/photos/{a}/details"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(details.json["tags"], json!(["dog"]));
    // Two photos make an event; the same picture twice is no duplicate suggestion.
    let r = send(&app, "GET", "/api/photos/events", Some(&owner), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 1, "{:?}", r.json);
    let r = send(&app, "GET", "/api/photos/duplicates", Some(&owner), None).await;
    assert_eq!(r.json, json!([]));
    // Only admins manage people.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/photos/people/{}", uuid::Uuid::now_v7()),
        Some(&ana),
        Some(json!({"name": "Léa"})),
    )
    .await;
    assert_eq!(r.status, 403);

    // Turning descriptions and places on catches up with the photos already there.
    settings["descriptions"] = json!(true);
    settings["places"] = json!(true);
    settings["events"]["on"] = json!(false);
    let r = send(
        &app,
        "PUT",
        "/api/photos/settings",
        Some(&owner),
        Some(settings),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    drain(&state, 50).await;
    let photo = send(&app, "GET", &format!("/api/photos/{a}"), Some(&owner), None).await;
    assert_eq!(photo.json["caption"], "A dog in Geneva.");
    assert_eq!(photo.json["place_city"], "Geneva");
    let r = send(&app, "GET", "/api/photos/events", Some(&owner), None).await;
    assert_eq!(r.json, json!([]));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn member_photo_preferences(db: PgPool) {
    let (app, state) = app_with_models(db);
    let owner = owner(&app).await;
    let ana = member(&app, &owner, "ana@example.com").await;
    use_test_faces(&app, &owner).await;

    // Defaults, and validation.
    let r = send(&app, "GET", "/api/photos/preferences", Some(&ana), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["preferences"]["grid"], "medium");
    // Photos are private until their member shares them.
    assert_eq!(r.json["upload_space"], "mine");
    assert_eq!(r.json["me"], Value::Null);
    let mut prefs = r.json["preferences"].clone();
    prefs["slideshow_seconds"] = json!(1);
    let r = send(
        &app,
        "PUT",
        "/api/photos/preferences",
        Some(&ana),
        Some(prefs.clone()),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);

    // My choice wins over the household's default; without a space, the upload follows it.
    prefs["slideshow_seconds"] = json!(5);
    prefs["default_space"] = json!("family");
    let r = send(
        &app,
        "PUT",
        "/api/photos/preferences",
        Some(&ana),
        Some(prefs.clone()),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["upload_space"], "family");
    let shared = upload(&app, &ana, &jpeg([10, 10, 200], None), "ours.jpg", "").await;
    let uri = format!("/api/photos/{shared}");
    assert_eq!(
        send(&app, "GET", &uri, Some(&owner), None).await.status,
        200
    );
    let r = send(&app, "DELETE", &uri, Some(&ana), None).await;
    assert!(r.status < 300, "{:?}", r.json);
    prefs["default_space"] = Value::Null;
    let r = send(
        &app,
        "PUT",
        "/api/photos/preferences",
        Some(&ana),
        Some(prefs.clone()),
    )
    .await;
    assert_eq!(r.json["upload_space"], "mine");
    let private = upload(&app, &ana, &jpeg([10, 200, 10], None), "mine.jpg", "").await;

    let o1 = upload(&app, &owner, &jpeg(ORANGE, None), "o1.jpg", "family").await;
    let o2 = upload(
        &app,
        &owner,
        &jpeg([222, 142, 62], None),
        "o2.jpg",
        "family",
    )
    .await;
    let b1 = upload(&app, &owner, &jpeg(BLUE, None), "b1.jpg", "family").await;
    let b2 = upload(
        &app,
        &owner,
        &jpeg([62, 142, 222], None),
        "b2.jpg",
        "family",
    )
    .await;
    drain(&state, 100).await;
    let r = send(&app, "GET", "/api/photos", Some(&owner), None).await;
    assert!(!ids(&r.json).contains(&private));

    // Oldest first, and screenshots left out.
    let r = send(
        &app,
        "GET",
        "/api/photos?oldest_first=true",
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(ids(&r.json)[0], o1);
    sqlx::query("UPDATE photos SET document_kind = 'screenshot' WHERE id = $1::uuid")
        .bind(&b2)
        .execute(&state.db)
        .await
        .unwrap();
    let r = send(
        &app,
        "GET",
        "/api/photos?hide_documents=true",
        Some(&owner),
        None,
    )
    .await;
    assert!(!ids(&r.json).contains(&b2));
    assert!(ids(&r.json).contains(&b1));
    sqlx::query("UPDATE photos SET document_kind = NULL WHERE id = $1::uuid")
        .bind(&b2)
        .execute(&state.db)
        .await
        .unwrap();

    // The compatible download of a JPEG is the JPEG.
    let r = send_raw(
        &app,
        Request::get(format!(
            "/api/photos/{o1}/file?download=true&compatible=true"
        ))
        .header("authorization", format!("Bearer {owner}"))
        .body(Body::empty())
        .unwrap(),
    )
    .await;
    assert_eq!(r.0, 200);

    let r = send(&app, "GET", "/api/photos/people", Some(&ana), None).await;
    let people = r.json.as_array().unwrap().clone();
    assert_eq!(people.len(), 2, "{people:?}");
    let person_of = |photo: &str| {
        people
            .iter()
            .find(|p| p["cover_photo_id"] == photo)
            .map(|p| p["id"].as_str().unwrap().to_string())
    };
    let orange = person_of(&o1).or_else(|| person_of(&o2)).unwrap();
    let blue = person_of(&b1).or_else(|| person_of(&b2)).unwrap();

    // Ana is the orange person; nobody else can say they are.
    let r = send(
        &app,
        "PUT",
        "/api/photos/me",
        Some(&ana),
        Some(json!({"person_id": orange})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["me"], orange.as_str());
    let r = send(
        &app,
        "PUT",
        "/api/photos/me",
        Some(&owner),
        Some(json!({"person_id": orange})),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json);

    // Ana hides the blue person: they are no event cover for her.
    prefs["hidden_people"] = json!([blue]);
    let r = send(
        &app,
        "PUT",
        "/api/photos/preferences",
        Some(&ana),
        Some(prefs.clone()),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(&app, "GET", "/api/photos/events", Some(&ana), None).await;
    let covers: Vec<&str> = r.json[0]["cover_photo_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect();
    assert!(!covers.is_empty());
    assert!(!covers.contains(&b1.as_str()) && !covers.contains(&b2.as_str()));
    let r = send(&app, "GET", "/api/photos/events", Some(&owner), None).await;
    assert_eq!(r.json[0]["cover_photo_ids"].as_array().unwrap().len(), 4);

    // Ana keeps out of face recognition: her faces go, and new ones of her are not kept.
    let r = send(
        &app,
        "PUT",
        "/api/photos/me",
        Some(&ana),
        Some(json!({"person_id": orange, "keep_out": true})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["keep_out"], true);
    let faces: i64 =
        sqlx::query_scalar("SELECT count(*) FROM photo_faces WHERE person_id = $1::uuid")
            .bind(&orange)
            .fetch_one(&state.db)
            .await
            .unwrap();
    assert_eq!(faces, 0);
    let o3 = upload(
        &app,
        &owner,
        &jpeg([221, 141, 61], None),
        "o3.jpg",
        "family",
    )
    .await;
    drain(&state, 100).await;
    let faces: i64 =
        sqlx::query_scalar("SELECT count(*) FROM photo_faces WHERE photo_id = $1::uuid")
            .bind(&o3)
            .fetch_one(&state.db)
            .await
            .unwrap();
    assert_eq!(faces, 0, "a new face of Ana is dropped");
    let r = send(&app, "GET", "/api/photos/people", Some(&owner), None).await;
    let listed: Vec<&str> = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(listed, vec![blue.as_str()]);
    // Nobody can link her to another person meanwhile.
    let me = send(&app, "GET", "/api/me", Some(&ana), None).await;
    let ana_id = me.json["user"]["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "PATCH",
        &format!("/api/photos/people/{blue}"),
        Some(&owner),
        Some(json!({"user_id": ana_id})),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json);

    // Her digest tells her about the Family photos others added.
    prefs["new_photos"] = json!(true);
    let r = send(
        &app,
        "PUT",
        "/api/photos/preferences",
        Some(&ana),
        Some(prefs.clone()),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let household: uuid::Uuid = me.json["current_household_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let text = homy_core::digests::build(
        &state.db,
        household,
        ana_id.parse().unwrap(),
        chrono::Utc::now().date_naive(),
        false,
    )
    .await
    .unwrap()
    .unwrap();
    assert!(text.contains("5 new Family photos from others"), "{text}");

    // Back in: her person is no longer kept out, and her faces are found again, the one dropped
    // meanwhile too. Nobody else's faces move.
    let blue_faces = |db: PgPool, blue: String| async move {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM photo_faces WHERE person_id = $1::uuid")
            .bind(blue)
            .fetch_one(&db)
            .await
            .unwrap()
    };
    let blue_before = blue_faces(state.db.clone(), blue.clone()).await;
    let r = send(
        &app,
        "PUT",
        "/api/photos/me",
        Some(&ana),
        Some(json!({"person_id": orange, "keep_out": false})),
    )
    .await;
    assert_eq!(r.json["keep_out"], false);
    drain(&state, 100).await;
    let photos: Vec<String> = sqlx::query_scalar(
        "SELECT photo_id::text FROM photo_faces WHERE person_id = $1::uuid ORDER BY photo_id",
    )
    .bind(&orange)
    .fetch_all(&state.db)
    .await
    .unwrap();
    assert_eq!(photos.len(), 3, "{photos:?}");
    assert!(photos.contains(&o3));
    assert_eq!(
        blue_faces(state.db.clone(), blue.clone()).await,
        blue_before
    );
    let signature: Option<String> =
        sqlx::query_scalar("SELECT model FROM people_signatures WHERE person_id = $1::uuid")
            .bind(&orange)
            .fetch_optional(&state.db)
            .await
            .unwrap();
    assert_eq!(signature, None, "the signature is forgotten once done");
    // Running again finds nothing new.
    homy_jobs::enqueue(
        &state.db,
        homy_jobs::NewJob::new("photos.faces_back", json!({ "person_id": orange })),
    )
    .await
    .unwrap();
    drain(&state, 100).await;
    let again: i64 =
        sqlx::query_scalar("SELECT count(*) FROM photo_faces WHERE person_id = $1::uuid")
            .bind(&orange)
            .fetch_one(&state.db)
            .await
            .unwrap();
    assert_eq!(again, 3);
}

/// A noisy photo at the best JPEG quality: re-encoding it saves space.
fn big_jpeg(w: u32, h: u32) -> Vec<u8> {
    let img: ImageBuffer<Rgb<u8>, _> = ImageBuffer::from_fn(w, h, |x, y| {
        let n = (x.wrapping_mul(7919) ^ y.wrapping_mul(104729)) % 61;
        Rgb([(x % 256) as u8, (y % 256) as u8, (n * 4) as u8])
    });
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 100)
        .write_image(&img, w, h, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn compressed_storage_replaces_originals_and_remembers_them(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let ana = member(&app, &owner, "ana@example.com").await;
    let original = big_jpeg(2600, 1300);
    let old = upload(&app, &owner, &original, "old.jpg", "family").await;
    drain(&state, 20).await;

    // Stored as uploaded by default.
    let r = send(&app, "GET", "/api/photos/compression", Some(&owner), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["compressed"], 0);
    assert_eq!(r.json["waiting"], 1);
    let r = send(&app, "GET", "/api/photos/compression", Some(&ana), None).await;
    assert_eq!(r.status, 403);

    // The owner chooses compressed storage; a wrong quality is refused.
    let mut settings = send(&app, "GET", "/api/photos/settings", Some(&owner), None)
        .await
        .json;
    settings["compression"]["mode"] = json!("compressed");
    settings["compression"]["quality"] = json!(40);
    let r = send(
        &app,
        "PUT",
        "/api/photos/settings",
        Some(&owner),
        Some(settings.clone()),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    settings["compression"]["quality"] = json!(70);
    settings["compression"]["max_side"] = json!(2048);
    let r = send(
        &app,
        "PUT",
        "/api/photos/settings",
        Some(&owner),
        Some(settings.clone()),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);

    // The estimate says it gets smaller; then the library is compressed.
    let r = send(
        &app,
        "POST",
        "/api/photos/compression/estimate",
        Some(&owner),
        Some(settings["compression"].clone()),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["sampled"], 1);
    assert!(r.json["after_bytes"].as_i64().unwrap() < r.json["waiting_bytes"].as_i64().unwrap());
    let r = send(
        &app,
        "POST",
        "/api/photos/compression/run",
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.status, 202, "{:?}", r.json);
    drain(&state, 20).await;

    let r = send(
        &app,
        "GET",
        &format!("/api/photos/{old}"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.json["width"], 2048, "{:?}", r.json);
    let (sha, size, saved): (Option<String>, Option<i64>, Option<i64>) = sqlx::query_as(
        "SELECT original_sha256, original_size, (compression->>'saved')::bigint
         FROM photos WHERE id = $1::uuid",
    )
    .bind(&old)
    .fetch_one(&state.db)
    .await
    .unwrap();
    use sha2::Digest;
    assert_eq!(
        sha.unwrap(),
        format!("{:x}", sha2::Sha256::digest(&original))
    );
    assert_eq!(size.unwrap(), original.len() as i64);
    assert!(saved.unwrap() > 0);
    let r = send(&app, "GET", "/api/photos/compression", Some(&owner), None).await;
    assert_eq!(
        (r.json["compressed"].as_i64(), r.json["waiting"].as_i64()),
        (Some(1), Some(0))
    );
    // The download is the compressed JPEG now.
    let (status, _, bytes) = send_raw(
        &app,
        Request::get(format!("/api/photos/{old}/file?download=true"))
            .header("authorization", format!("Bearer {owner}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, 200);
    assert!(bytes.len() < original.len());
    // Only one file for the photo is left: the old one is gone.
    let files: i64 = sqlx::query_scalar("SELECT count(*) FROM files WHERE sha256 = $1")
        .bind(format!("{:x}", sha2::Sha256::digest(&original)))
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(files, 0);

    // A new photo is compressed as it comes; a tiny one that wouldn't shrink is kept.
    let new = upload(&app, &ana, &big_jpeg(1200, 900), "new.jpg", "family").await;
    let mut tiny = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut tiny, 10)
        .write_image(&[9u8; 16 * 16 * 3], 16, 16, image::ExtendedColorType::Rgb8)
        .unwrap();
    let small = upload(&app, &ana, &tiny, "tiny.jpg", "family").await;
    drain(&state, 30).await;
    let how = |id: String| {
        let db = state.db.clone();
        async move {
            sqlx::query_scalar::<_, Option<Value>>(
                "SELECT compression FROM photos WHERE id = $1::uuid",
            )
            .bind(id)
            .fetch_one(&db)
            .await
            .unwrap()
            .unwrap_or(Value::Null)
        }
    };
    assert!(how(new).await["saved"].as_i64().unwrap() > 0);
    assert_eq!(how(small).await["kept"], "larger");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn one_photo_is_compressed_on_request_while_the_library_stays_original(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let ana = member(&app, &owner, "ana@example.com").await;
    let original = big_jpeg(2600, 1300);
    let one = upload(&app, &owner, &original, "one.jpg", "family").await;
    let two = upload(&app, &owner, &big_jpeg(1600, 1200), "two.jpg", "family").await;
    drain(&state, 20).await;

    let path = format!("/api/photos/{one}/compress");
    let r = send(&app, "POST", &path, Some(&ana), None).await;
    assert_eq!(r.status, 403);
    let r = send(&app, "POST", &path, Some(&owner), None).await;
    assert_eq!(r.status, 202, "{:?}", r.json);
    drain(&state, 20).await;

    let r = send(
        &app,
        "GET",
        &format!("/api/photos/{one}"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.json["compressed"], true, "{:?}", r.json);
    assert!(r.json["size_bytes"].as_i64().unwrap() < original.len() as i64);
    // The other photo stays original: the household still stores originals.
    let r = send(
        &app,
        "GET",
        &format!("/api/photos/{two}"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.json["compressed"], false);
    // Asking again changes nothing.
    let r = send(&app, "POST", &path, Some(&owner), None).await;
    assert_eq!(r.status, 409);
    let r = send(
        &app,
        "POST",
        &format!("/api/photos/{}/compress", uuid::Uuid::now_v7()),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
}

/// A printed page on a dark table; `seed` makes different pages.
fn paper(seed: u32) -> Vec<u8> {
    let (w, h) = (600, 760);
    let img: ImageBuffer<Rgb<u8>, _> = ImageBuffer::from_fn(w, h, |x, y| {
        let on_page = (120..480).contains(&x) && (76..684).contains(&y);
        let margin = (150..450).contains(&x) && (108 + seed..652).contains(&y);
        match (on_page, margin && y % 10 < 5 && x % 5 < 2) {
            (false, _) => Rgb([60, 45, 35]),
            (true, true) => Rgb([40, 40, 45]),
            (true, false) => Rgb([235, 232, 225]),
        }
    });
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92)
        .write_image(&img, w, h, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn without_ai_documents_are_suggested_and_members_decide(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let owner = owner(&app).await;
    let ana = member(&app, &owner, "ana@example.com").await;
    let bill = upload(&app, &owner, &paper(0), "bill.jpg", "family").await;
    let drawing = upload(&app, &owner, &paper(120), "drawing.jpg", "family").await;
    let private = upload(&app, &owner, &paper(240), "private.jpg", "mine").await;
    let lake = upload(
        &app,
        &owner,
        &jpeg(BLUE, Some(geneva())),
        "lake.jpg",
        "family",
    )
    .await;
    drain(&state, 50).await;

    let suggested = async |token: &str| {
        let r = send(&app, "GET", "/api/photos/documents", Some(token), None).await;
        assert_eq!(r.status, 200, "{:?}", r.json);
        let mut ids: Vec<String> = r
            .json
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["id"].as_str().unwrap().to_string())
            .collect();
        ids.sort();
        ids
    };
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v
    };
    // Nothing moved by itself, and each member is only asked about photos they see.
    assert_eq!(
        suggested(&owner).await,
        sorted(vec![bill.clone(), drawing.clone(), private.clone()])
    );
    assert_eq!(
        suggested(&ana).await,
        sorted(vec![bill.clone(), drawing.clone()])
    );
    let details = async |id: &str| {
        let path = format!("/api/photos/{id}/details");
        send(&app, "GET", &path, Some(&owner), None).await.json
    };
    let d = details(&bill).await;
    assert_eq!(d["suggest_document"], true);
    assert_eq!(d["simple_description"], true);
    assert_eq!(details(&lake).await["suggest_document"], false);

    let answer = async |token: &str, id: &str, document: bool| {
        let path = format!("/api/photos/{id}/document");
        let body = json!({ "document": document });
        send(&app, "POST", &path, Some(token), Some(body))
            .await
            .status
    };
    assert_eq!(answer(&ana, &private, true).await, 404);
    // Kept as a photo: not suggested again, even when the library is analysed again.
    assert_eq!(answer(&owner, &drawing, false).await, 204);
    sqlx::query("UPDATE photos SET analysis = '{}'")
        .execute(&state.db)
        .await
        .unwrap();
    send(&app, "POST", "/api/photos/analysis", Some(&owner), None).await;
    drain(&state, 50).await;
    assert_eq!(suggested(&ana).await, vec![bill.clone()]);
    // A document: it leaves Photos for the Inbox of the member who said so.
    assert_eq!(answer(&owner, &bill, true).await, 204);
    let r = send(
        &app,
        "GET",
        &format!("/api/photos/{bill}"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    let r = send(&app, "GET", "/api/inbox", Some(&owner), None).await;
    assert!(r.json.to_string().contains("bill.jpg"), "{:?}", r.json);

    // Off: no suggestion left.
    let off = async |cap: &str| {
        let path = format!("/api/ai/capabilities/{cap}");
        let body = json!({"source": "off"});
        let r = send(&app, "PUT", &path, Some(&owner), Some(body)).await;
        assert_eq!(r.status, 200, "{:?}", r.json);
    };
    let switch = async |on: bool| {
        let path = "/api/photos/settings";
        let mut s = send(&app, "GET", path, Some(&owner), None).await.json;
        s["documents"] = json!(on);
        let r = send(&app, "PUT", path, Some(&owner), Some(s)).await;
        assert_eq!(r.status, 200, "{:?}", r.json);
    };
    switch(false).await;
    assert!(suggested(&owner).await.is_empty());
    off("photo_captions").await;
    let d = details(&private).await;
    assert_eq!(d["suggest_document"], false);
    assert_eq!(d["simple_description"], false);

    // The simple search finds places; off, words are refused and filters still work.
    let search = async |q: &str| {
        let path = format!("/api/photos/search?{q}");
        send(&app, "GET", &path, Some(&owner), None).await
    };
    assert_eq!(ids(&search("q=geneva").await.json), vec![lake.clone()]);
    off("photo_vision").await;
    assert_eq!(search("q=geneva").await.status, 400);
    assert_eq!(ids(&search("place=Geneva").await.json), vec![lake]);
}

/// Who the faces of a photo are: the model that found each, its person's name, and whether it is hidden.
async fn faces_of(state: &AppState, photo: &str) -> Vec<(String, Option<String>, bool)> {
    sqlx::query_as(
        "SELECT f.model, pe.name, f.hidden FROM photo_faces f
         LEFT JOIN people pe ON pe.id = f.person_id
         WHERE f.photo_id = $1::uuid ORDER BY f.model",
    )
    .bind(photo)
    .fetch_all(&state.db)
    .await
    .unwrap()
}

async fn face_count(state: &AppState, photos: &[&String]) -> i64 {
    let photos: Vec<String> = photos.iter().map(|p| p.to_string()).collect();
    sqlx::query_scalar("SELECT count(*) FROM photo_faces WHERE photo_id::text = ANY($1)")
        .bind(photos)
        .fetch_one(&state.db)
        .await
        .unwrap()
}

/// The person on a photo.
async fn person_on(state: &AppState, photo: &str) -> String {
    sqlx::query_scalar("SELECT person_id::text FROM photo_faces WHERE photo_id = $1::uuid")
        .bind(photo)
        .fetch_one(&state.db)
        .await
        .unwrap()
}

async fn add(app: &Router, token: &str, rgb: [u8; 3], name: &str) -> String {
    upload(app, token, &jpeg(rgb, None), name, "family").await
}

async fn patch(app: &Router, token: &str, uri: String, body: Value) {
    let r = send(app, "PATCH", &uri, Some(token), Some(body)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn changing_the_face_model_keeps_people_and_corrections(db: PgPool) {
    let (app, state) = app_with_models(db);
    let owner = owner(&app).await;
    use_test_faces(&app, &owner).await;
    let mut orange = Vec::new();
    for i in 0..4u8 {
        orange.push(add(&app, &owner, [220 + i, 140, 60], &format!("o{i}.jpg")).await);
    }
    let mut blue = Vec::new();
    for i in 0..3u8 {
        blue.push(add(&app, &owner, [60 + i, 140, 220], &format!("b{i}.jpg")).await);
    }
    drain(&state, 100).await;
    let (mia, tom) = (
        person_on(&state, &orange[0]).await,
        person_on(&state, &blue[0]).await,
    );
    for (id, name) in [(&mia, "Mia"), (&tom, "Tom")] {
        patch(
            &app,
            &owner,
            format!("/api/photos/people/{id}"),
            json!({"name": name}),
        )
        .await;
    }
    // Three corrections: one face is Tom's after all, one is no one known, one is hidden.
    let face = async |photo: &str| -> String {
        sqlx::query_scalar("SELECT id::text FROM photo_faces WHERE photo_id = $1::uuid")
            .bind(photo)
            .fetch_one(&state.db)
            .await
            .unwrap()
    };
    for (photo, change) in [
        (&orange[1], json!({"person_id": tom})),
        (&orange[2], json!({"unassign": true})),
        (&blue[1], json!({"hidden": true})),
    ] {
        let id = face(photo).await;
        patch(&app, &owner, format!("/api/photos/faces/{id}"), change).await;
    }
    // A face the other model won't find: its named person stays on the photo.
    let missed = add(&app, &owner, [90, 200, 90], "missed.jpg").await;
    drain(&state, 100).await;
    sqlx::query("UPDATE photo_faces SET person_id = $2::uuid, box = '{0,0,0.01,0.01}' WHERE photo_id = $1::uuid")
        .bind(&missed)
        .bind(&mia)
        .execute(&state.db)
        .await
        .unwrap();

    let mut added = Vec::new();
    for (i, model) in ["test-faces-2", "test-faces"].into_iter().enumerate() {
        use_faces(&app, &owner, model).await;
        // Added while the library is still to be read again: they wait for the people Homy knows.
        for k in 0..2u8 {
            let rgb = [224 + k + 2 * i as u8, 140, 60];
            added.push(add(&app, &owner, rgb, &format!("new{i}{k}.jpg")).await);
        }
        drain(&state, 200).await;
        let is =
            |name: Option<&str>, hidden| vec![(model.to_string(), name.map(String::from), hidden)];
        assert_eq!(faces_of(&state, &orange[0]).await, is(Some("Mia"), false));
        assert_eq!(faces_of(&state, &orange[3]).await, is(Some("Mia"), false));
        assert_eq!(
            faces_of(&state, &orange[1]).await,
            is(Some("Tom"), false),
            "moved"
        );
        assert_eq!(
            faces_of(&state, &orange[2]).await,
            is(None, false),
            "taken off"
        );
        assert_eq!(
            faces_of(&state, &blue[1]).await,
            is(Some("Tom"), true),
            "hidden"
        );
        assert_eq!(faces_of(&state, &blue[2]).await, is(Some("Tom"), false));
        assert!(
            faces_of(&state, &missed)
                .await
                .iter()
                .any(|f| f.1.as_deref() == Some("Mia")),
            "still named"
        );
        for photo in &added {
            let who = faces_of(&state, photo).await;
            assert!(
                matches!(who[..], [(_, Some(ref n), false)] if n == "Mia" || n == "Tom"),
                "{who:?}"
            );
        }
        assert_eq!(person_on(&state, &orange[0]).await, mia);
        let people: i64 = sqlx::query_scalar("SELECT count(*) FROM people")
            .fetch_one(&state.db)
            .await
            .unwrap();
        assert_eq!(people, 2, "nobody new, nobody lost");
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn members_who_keep_out_stay_out_when_the_face_model_changes(db: PgPool) {
    let (app, state) = app_with_models(db);
    let owner = owner(&app).await;
    let ana = member(&app, &owner, "ana@example.com").await;
    use_test_faces(&app, &owner).await;
    let mut hers = Vec::new();
    for i in 0..3u8 {
        hers.push(add(&app, &owner, [220 + i, 140, 60], &format!("o{i}.jpg")).await);
    }
    let blue = add(&app, &owner, BLUE, "b0.jpg").await;
    let blue2 = add(&app, &owner, [62, 142, 222], "b1.jpg").await;
    drain(&state, 100).await;
    let me = person_on(&state, &hers[0]).await;
    let tom = person_on(&state, &blue).await;
    let keep_out = async |out: bool| {
        let r = send(
            &app,
            "PUT",
            "/api/photos/me",
            Some(&ana),
            Some(json!({"person_id": me, "keep_out": out})),
        )
        .await;
        assert_eq!(r.status, 200, "{:?}", r.json);
    };
    keep_out(true).await;

    // Both ways, in the photos already there and in new ones.
    for (i, model) in ["test-faces-2", "test-faces"].into_iter().enumerate() {
        use_faces(&app, &owner, model).await;
        hers.push(add(&app, &owner, [224 + i as u8, 140, 60], &format!("n{i}.jpg")).await);
        drain(&state, 200).await;
        assert_eq!(
            face_count(&state, &hers.iter().collect::<Vec<_>>()).await,
            0,
            "{model}"
        );
        assert_eq!(person_on(&state, &blue).await, tom);
        assert_eq!(person_on(&state, &blue2).await, tom);
    }

    // The new model has learned who to leave out: the old one can go.
    let r = send(
        &app,
        "DELETE",
        "/api/instance/models/test-faces",
        Some(&owner),
        None,
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    use_faces(&app, &owner, "test-faces-2").await;
    hers.push(add(&app, &owner, [226, 140, 60], "late.jpg").await);
    let blue3 = add(&app, &owner, [64, 142, 222], "b2.jpg").await;
    drain(&state, 200).await;
    assert_eq!(
        face_count(&state, &hers.iter().collect::<Vec<_>>()).await,
        0
    );
    assert_eq!(person_on(&state, &blue3).await, tom);

    // Back in: she is found again in every photo, with the model used now.
    keep_out(false).await;
    drain(&state, 200).await;
    for photo in &hers {
        assert_eq!(person_on(&state, photo).await, me);
    }
    assert_eq!(person_on(&state, &blue).await, tom);
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM people_signatures")
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(kept, 0, "the signatures are forgotten once done");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn without_the_old_face_model_no_face_that_may_be_a_member_who_keeps_out_is_kept(db: PgPool) {
    let (app, state) = app_with_models(db);
    let owner = owner(&app).await;
    let ana = member(&app, &owner, "ana@example.com").await;
    use_test_faces(&app, &owner).await;
    let o1 = add(&app, &owner, ORANGE, "o1.jpg").await;
    let o2 = add(&app, &owner, [222, 142, 62], "o2.jpg").await;
    let b1 = add(&app, &owner, BLUE, "b1.jpg").await;
    let b2 = add(&app, &owner, [62, 142, 222], "b2.jpg").await;
    drain(&state, 100).await;
    let (me, tom) = (person_on(&state, &o1).await, person_on(&state, &b1).await);
    let r = send(
        &app,
        "PUT",
        "/api/photos/me",
        Some(&ana),
        Some(json!({"person_id": me, "keep_out": true})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);

    // The model that knows her face is deleted before the other has read anything.
    let r = send(
        &app,
        "DELETE",
        "/api/instance/models/test-faces",
        Some(&owner),
        None,
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    use_faces(&app, &owner, "test-faces-2").await;
    drain(&state, 200).await;
    let o3 = add(&app, &owner, [221, 141, 61], "o3.jpg").await;
    let b3 = add(&app, &owner, [61, 141, 221], "b3.jpg").await;
    drain(&state, 200).await;
    assert_eq!(face_count(&state, &[&o1, &o2, &o3]).await, 0);
    for photo in [&b1, &b2, &b3] {
        assert_eq!(
            person_on(&state, photo).await,
            tom,
            "people Homy knows are still found"
        );
    }
}
