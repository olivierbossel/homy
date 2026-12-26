//! Photos to sort out: blurry ones, shots that are almost the same; and people named by hand.

use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use homy_api::state::AppState;
use image::{DynamicImage, GrayImage, ImageFormat, Luma};
use serde_json::{Value, json};
use sqlx::PgPool;

/// The end-to-end tests' model catalog, with its own data folder.
fn app(db: PgPool) -> (Router, AppState) {
    let catalog = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../e2e/fixtures/models/catalog.json");
    let data = std::env::temp_dir().join(format!("homy-quality-{}", uuid::Uuid::new_v4()));
    test_app_with_state(
        db,
        &[
            ("HOMY_MODEL_CATALOG", catalog.to_str().unwrap()),
            ("HOMY_DATA_DIR", data.to_str().unwrap()),
        ],
    )
}

/// Blocks of greys, different for each seed: a photo full of edges.
fn detailed(seed: u32) -> DynamicImage {
    DynamicImage::ImageLuma8(GrayImage::from_fn(640, 480, |x, y| {
        let n = (x / 8 + y / 8 * 80 + 1).wrapping_mul(2_654_435_761) ^ seed.wrapping_mul(40_503);
        Luma([(n.wrapping_mul(1_103_515_245) >> 24) as u8])
    }))
}

fn png(img: &DynamicImage) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

async fn upload(app: &Router, token: &str, img: &DynamicImage, name: &str, space: &str) -> String {
    let b = "homyboundary";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\n{space}\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
         Content-Type: image/png\r\n\r\n"
    )
    .into_bytes();
    body.extend(png(img));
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

async fn join(app: &Router, owner: &str, email: &str, profile: Value) -> String {
    let path = "/api/households/current/invites";
    let inv = send(app, "POST", path, Some(owner), Some(profile)).await;
    let r = register(app, email, inv.json["code"].as_str()).await;
    r.json["token"].as_str().unwrap().to_string()
}

async fn get(app: &Router, token: &str, path: &str) -> Value {
    let r = send(app, "GET", path, Some(token), None).await;
    assert_eq!(r.status, 200, "{path}: {:?}", r.json);
    r.json
}

fn ids(list: &Value) -> Vec<&str> {
    let list = list.as_array().unwrap();
    list.iter().map(|p| p["id"].as_str().unwrap()).collect()
}

async fn set(app: &Router, token: &str, capability: &str, body: Value) {
    let path = format!("/api/ai/capabilities/{capability}");
    let r = send(app, "PUT", &path, Some(token), Some(body)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn blurry_photos_are_suggested_until_a_member_keeps_them(db: PgPool) {
    let (app, state) = app(db);
    let owner = owner(&app).await;
    let ana = join(&app, &owner, "ana@example.com", json!({"role": "member"})).await;
    let blurred = |seed: u32, by: f32| detailed(seed).blur(by);
    upload(&app, &owner, &detailed(1), "sharp.png", "family").await;
    let blurry = upload(&app, &owner, &blurred(2, 3.0), "blurry.png", "family").await;
    let worse = upload(&app, &owner, &blurred(3, 5.0), "worse.png", "family").await;
    let private = upload(&app, &owner, &blurred(4, 4.0), "private.png", "mine").await;
    drain(&state, 50).await;

    // Blurriest first, and each member only sees photos of their spaces.
    let list = get(&app, &owner, "/api/photos/blurry").await;
    assert_eq!(ids(&list), [&worse, &private, &blurry]);
    let list = get(&app, &ana, "/api/photos/blurry").await;
    assert_eq!(ids(&list), [&worse, &blurry]);

    let keep = async |token: &str, id: &str| {
        let path = format!("/api/photos/{id}/keep-blurry");
        send(&app, "POST", &path, Some(token), None).await.status
    };
    assert_eq!(keep(&ana, &private).await, 404);
    assert_eq!(keep(&ana, &worse).await, 204);
    // Kept for good, also when the library is analysed again.
    sqlx::query("UPDATE photos SET analysis = '{}', sharpness = NULL")
        .execute(&state.db)
        .await
        .unwrap();
    homy_core::photos::analysis::backfill_all(&state.db)
        .await
        .unwrap();
    drain(&state, 50).await;
    let list = get(&app, &ana, "/api/photos/blurry").await;
    assert_eq!(ids(&list), [&blurry]);

    // The household turns suggestions off.
    let path = "/api/photos/settings";
    let mut s = get(&app, &owner, path).await;
    s["duplicates"] = json!(false);
    send(&app, "PUT", path, Some(&owner), Some(s)).await;
    assert_eq!(get(&app, &ana, "/api/photos/blurry").await, json!([]));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_local_model_finds_shots_that_are_almost_the_same(db: PgPool) {
    let (app, state) = app(db);
    let owner = owner(&app).await;
    let of = |settings: &Value, cap: &str| {
        let caps = settings["capabilities"].as_array().unwrap();
        caps.iter()
            .find(|c| c["capability"] == cap)
            .unwrap()
            .clone()
    };
    // Without AI unless the owner chooses, although the server has a model for it.
    let quality = of(
        &get(&app, &owner, "/api/ai/settings").await,
        "photo_quality",
    );
    assert_eq!(quality["source"], "simple");
    assert_eq!(quality["sources"], json!(["simple", "local"]));
    assert_eq!(quality["recommended"], Value::Null);

    let a = upload(&app, &owner, &detailed(1), "a.png", "family").await;
    let b = upload(&app, &owner, &detailed(2), "b.png", "family").await;
    let later = upload(&app, &owner, &detailed(3), "later.png", "family").await;
    let taken = async |id: &str, at: &str| {
        sqlx::query("UPDATE photos SET taken_at = $2::timestamptz WHERE id = $1::uuid")
            .bind(id)
            .bind(at)
            .execute(&state.db)
            .await
            .unwrap();
    };
    taken(&a, "2026-07-01T10:00:00Z").await;
    taken(&b, "2026-07-01T10:00:20Z").await;
    taken(&later, "2026-07-01T10:05:00Z").await;
    drain(&state, 50).await;
    assert_eq!(get(&app, &owner, "/api/photos/duplicates").await, json!([]));

    for _ in 0..100 {
        let r = send(
            &app,
            "PUT",
            "/api/instance/models/tiny-clip",
            Some(&owner),
            None,
        )
        .await;
        if r.json["status"] == "ready" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    // Search stays without AI: photos are indexed for this alone.
    set(&app, &owner, "photo_vision", json!({"source": "simple"})).await;
    let local = json!({"source": "local", "model_id": "tiny-clip"});
    set(&app, &owner, "photo_quality", local).await;
    drain(&state, 50).await;
    // The stand-in model can't look at photos: these are the vectors a real one would give.
    for (id, vector) in [(&a, "[1,0,0]"), (&b, "[0.98,0.2,0]"), (&later, "[1,0,0]")] {
        let done: Value = sqlx::query_scalar("SELECT analysis FROM photos WHERE id = $1::uuid")
            .bind(id)
            .fetch_one(&state.db)
            .await
            .unwrap();
        assert_eq!(done["photo_search"], "local:tiny-clip");
        sqlx::query(
            "UPDATE photos SET embedding = $2::vector, embed_model = 'tiny-clip'
             WHERE id = $1::uuid",
        )
        .bind(id)
        .bind(vector)
        .execute(&state.db)
        .await
        .unwrap();
    }
    let groups = get(&app, &owner, "/api/photos/duplicates").await;
    assert_eq!(groups.as_array().unwrap().len(), 1, "{groups:?}");
    let mut found = ids(&groups[0]["photos"]);
    found.sort();
    let mut want = [a.as_str(), b.as_str()];
    want.sort();
    assert_eq!(found, want, "the one taken minutes later is another photo");

    // No service looks at photos for this.
    let r = send(
        &app,
        "PUT",
        "/api/ai/capabilities/photo_quality",
        Some(&owner),
        Some(json!({"source": "off"})),
    )
    .await;
    assert_eq!(r.status, 400);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn members_say_who_is_in_a_photo_without_a_model(db: PgPool) {
    let (app, state) = app(db);
    let owner = owner(&app).await;
    let ana = join(&app, &owner, "ana@example.com", json!({"role": "member"})).await;
    let guest = json!({"role": "member", "profile": "guest"});
    let guest = join(&app, &owner, "guest@example.com", guest).await;
    let one = upload(&app, &owner, &detailed(1), "1.png", "family").await;
    let two = upload(&app, &owner, &detailed(2), "2.png", "family").await;
    let private = upload(&app, &owner, &detailed(3), "3.png", "mine").await;
    drain(&state, 50).await;
    set(&app, &owner, "faces", json!({"source": "simple"})).await;

    let name = async |token: &str, photo: &str, body: Value| {
        let path = format!("/api/photos/{photo}/people");
        send(&app, "POST", &path, Some(token), Some(body)).await
    };
    let by_name = |n: &str| json!({ "name": n });
    // Guests don't see the Family's photos.
    assert_eq!(name(&guest, &one, by_name("Léa")).await.status, 404);
    assert_eq!(name(&ana, &private, by_name("Léa")).await.status, 404);
    assert_eq!(name(&ana, &one, by_name("  ")).await.status, 400);

    let r = name(&ana, &one, by_name("Léa")).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json[0]["person_name"], "Léa");
    assert_eq!(r.json[0]["box"], Value::Null);
    let lea = r.json[0]["person_id"].clone();
    // The same name is the same person, once per photo.
    let r = name(&owner, &two, by_name("léa")).await;
    assert_eq!(r.json[0]["person_id"], lea);
    let r = name(&owner, &two, json!({ "person_id": lea })).await;
    assert_eq!(r.json.as_array().unwrap().len(), 1);
    // Someone named only on a private photo is nobody to others.
    let r = name(&owner, &private, by_name("Max")).await;
    let max = r.json[0]["person_id"].clone();
    assert_eq!(
        name(&ana, &one, json!({ "person_id": max })).await.status,
        404
    );

    let people = get(&app, &ana, "/api/photos/people").await;
    assert_eq!(people.as_array().unwrap().len(), 1, "{people:?}");
    assert_eq!(people[0]["photos"], 2);
    assert_eq!(people[0]["cover_box"], Value::Null);
    let found = get(&app, &ana, "/api/photos/search?q=l%C3%A9a").await;
    assert_eq!(found["total"], 2);

    // Merging people named on the same photo leaves one.
    let tom = name(&owner, &one, by_name("Tom")).await.json;
    let tom = tom
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["person_name"] == "Tom");
    let path = format!(
        "/api/photos/people/{}/merge",
        tom.unwrap()["person_id"].as_str().unwrap()
    );
    let r = send(
        &app,
        "POST",
        &path,
        Some(&ana),
        Some(json!({ "into": lea })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let details = get(&app, &ana, &format!("/api/photos/{one}/details")).await;
    assert_eq!(details["people_by_hand"], true);
    assert_eq!(details["faces"].as_array().unwrap().len(), 1);

    // Another analysis keeps them.
    sqlx::query("UPDATE photos SET analysis = '{}'")
        .execute(&state.db)
        .await
        .unwrap();
    send(&app, "POST", "/api/photos/analysis", Some(&owner), None).await;
    drain(&state, 50).await;
    let details = get(&app, &ana, &format!("/api/photos/{one}/details")).await;
    let face = details["faces"][0]["id"].as_str().unwrap().to_string();

    // Taken off a photo; with no photo left, the person goes.
    let off = async |face: &str| {
        let path = format!("/api/photos/faces/{face}");
        let body = json!({"unassign": true});
        let r = send(&app, "PATCH", &path, Some(&ana), Some(body)).await;
        assert_eq!(r.status, 200, "{:?}", r.json);
    };
    off(&face).await;
    assert_eq!(get(&app, &ana, "/api/photos/people").await[0]["photos"], 1);
    let details = get(&app, &ana, &format!("/api/photos/{two}/details")).await;
    off(details["faces"][0]["id"].as_str().unwrap()).await;
    assert_eq!(get(&app, &ana, "/api/photos/people").await, json!([]));

    // Someone who keeps out isn't named again.
    let r = name(&ana, &one, by_name("Ana")).await;
    let me = r.json[0]["person_id"].clone();
    let body = json!({"person_id": me, "keep_out": true});
    let r = send(&app, "PUT", "/api/photos/me", Some(&ana), Some(body)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(name(&owner, &one, by_name("ana")).await.status, 409);

    // Off: no one is named.
    set(&app, &owner, "faces", json!({"source": "off"})).await;
    assert_eq!(name(&owner, &one, by_name("Léa")).await.status, 400);
    let details = get(&app, &ana, &format!("/api/photos/{one}/details")).await;
    assert_eq!(details["people_by_hand"], false);
}
