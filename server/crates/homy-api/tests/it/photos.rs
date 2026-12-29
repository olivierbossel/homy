use crate::common;
use axum::{Router, body::Body, http::Request, routing::post};
use common::*;
use image::{ImageBuffer, ImageEncoder, Rgb};
use serde_json::{Value, json};
use sqlx::PgPool;

/// A little-endian TIFF block with Orientation and DateTime, as cameras write it.
pub(crate) fn exif_block(date: &str, orientation: u16) -> Vec<u8> {
    let mut t = b"II".to_vec();
    t.extend(42u16.to_le_bytes());
    t.extend(8u32.to_le_bytes());
    t.extend(2u16.to_le_bytes());
    t.extend(0x0112u16.to_le_bytes());
    t.extend(3u16.to_le_bytes());
    t.extend(1u32.to_le_bytes());
    t.extend(orientation.to_le_bytes());
    t.extend([0, 0]);
    t.extend(0x0132u16.to_le_bytes());
    t.extend(2u16.to_le_bytes());
    t.extend(20u32.to_le_bytes());
    t.extend(38u32.to_le_bytes());
    t.extend(0u32.to_le_bytes());
    t.extend(date.as_bytes());
    t.push(0);
    t
}

fn jpeg(w: u32, h: u32, exif: Option<Vec<u8>>) -> Vec<u8> {
    let img: ImageBuffer<Rgb<u8>, _> = ImageBuffer::from_pixel(w, h, Rgb([40, 120, 200]));
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new(&mut out);
    if let Some(e) = exif {
        enc.set_exif_metadata(e).unwrap();
    }
    enc.write_image(&img, w, h, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

pub(crate) async fn multipart(
    app: &Router,
    token: &str,
    uri: &str,
    name: &str,
    mime: &str,
    bytes: &[u8],
    fields: &[(&str, &str)],
) -> (u16, Value) {
    let b = "homyboundary";
    let mut body = Vec::new();
    for (k, v) in fields {
        body.extend(
            format!("--{b}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    body.extend(
        format!(
            "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: {mime}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn get_raw(app: &Router, token: &str, uri: &str) -> (u16, String, Vec<u8>) {
    let req = Request::get(uri)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    send_raw(app, req).await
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

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn timeline_thumbnails_and_albums(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let ana = member(&app, &t, "ana@example.com").await;
    let r = send(
        &app,
        "PATCH",
        "/api/me/preferences",
        Some(&t),
        Some(json!({"time_zone": "Europe/Zurich"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);

    let beach = jpeg(1600, 900, Some(exif_block("2024:07:14 18:30:00", 6)));
    let (s, p1) = multipart(
        &app,
        &t,
        "/api/photos",
        "beach.jpg",
        "image/jpeg",
        &beach,
        &[("space", "family")],
    )
    .await;
    assert_eq!(s, 201, "{p1:?}");
    assert_eq!(p1["status"], "pending");
    let (s, p2) = multipart(
        &app,
        &t,
        "/api/photos",
        "me.jpg",
        "image/jpeg",
        &jpeg(300, 400, None),
        &[("space", "mine")],
    )
    .await;
    assert_eq!(s, 201);
    let (s, err) = multipart(
        &app,
        &t,
        "/api/photos",
        "notes.txt",
        "text/plain",
        b"hello",
        &[],
    )
    .await;
    assert_eq!(s, 400, "{err:?}");
    let (beach_id, me_id) = (p1["id"].as_str().unwrap(), p2["id"].as_str().unwrap());

    // Until the thumbnail exists, the original is served.
    let (s, ct, _) = get_raw(&app, &t, &format!("/api/photos/{beach_id}/thumbnail")).await;
    assert_eq!((s, ct.as_str()), (200, "image/jpeg"));

    let worker = homy_api::worker::worker(&state);
    while worker.run_once().await.unwrap() {}

    let r = send(
        &app,
        "GET",
        &format!("/api/photos/{beach_id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["status"], "ready", "{:?}", r.json);
    // Turned upright from EXIF, dated in the uploader's time zone.
    assert_eq!(
        (r.json["width"].as_i64(), r.json["height"].as_i64()),
        (Some(900), Some(1600))
    );
    assert_eq!(r.json["taken_at"], "2024-07-14T16:30:00Z");
    // Its blur comes with it; one from before blurs gets the same from its thumbnail.
    let blur = r.json["thumbhash"].as_str().unwrap().to_string();
    assert!((20..=36).contains(&blur.len()), "{blur}");
    sqlx::query("UPDATE photos SET thumbhash = NULL")
        .execute(&state.db)
        .await
        .unwrap();
    homy_core::photos::blur::backfill_all(&state.db, &state.storage)
        .await
        .unwrap();
    let r = send(&app, "GET", "/api/photos", Some(&t), None).await;
    for p in r.json["items"].as_array().unwrap() {
        assert!(p["thumbhash"].is_string(), "{p:?}");
    }
    let (s, ct, thumb) = get_raw(&app, &t, &format!("/api/photos/{beach_id}/thumbnail")).await;
    assert_eq!((s, ct.as_str()), (200, "image/jpeg"));
    let small = image::load_from_memory(&thumb).unwrap();
    assert_eq!((small.width(), small.height()), (288, 512));
    // The browser keeps it: the grid shows the same photos again and again.
    let req = Request::get(format!("/api/photos/{beach_id}/thumbnail"))
        .header("authorization", format!("Bearer {t}"))
        .body(Body::empty())
        .unwrap();
    let kept = tower::ServiceExt::oneshot(app.clone(), req).await.unwrap();
    assert_eq!(kept.headers()["cache-control"], "private, max-age=3600");
    let (s, _, original) = get_raw(&app, &t, &format!("/api/photos/{beach_id}/file")).await;
    assert_eq!((s, original.len()), (200, beach.len()));

    // Timeline: newest first; months; filters.
    let r = send(&app, "GET", "/api/photos", Some(&t), None).await;
    assert_eq!(r.json["total"], 2);
    assert_eq!(r.json["items"][0]["id"], me_id);
    let r = send(&app, "GET", "/api/photos/months", Some(&t), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 2);
    assert_eq!(r.json[1], json!({"month": "2024-07", "count": 1}));
    let r = send(&app, "GET", "/api/photos?month=2024-07", Some(&t), None).await;
    assert_eq!(r.json["items"][0]["id"], beach_id);
    let r = send(&app, "GET", "/api/photos?space=mine", Some(&t), None).await;
    assert_eq!(r.json["total"], 1);
    let r = send(&app, "GET", "/api/photos?month=July", Some(&t), None).await;
    assert_eq!(r.status, 400);

    // Albums count only the photos each member can see.
    let r = send(
        &app,
        "POST",
        "/api/albums",
        Some(&t),
        Some(json!({"name": "Summer", "space": "family"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let album = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        &format!("/api/albums/{album}/photos"),
        Some(&t),
        Some(json!({"photo_ids": [beach_id, me_id]})),
    )
    .await;
    assert_eq!(r.json["photo_count"], 2, "{:?}", r.json);
    let r = send(&app, "GET", "/api/albums", Some(&ana), None).await;
    assert_eq!(r.json[0]["photo_count"], 1);
    assert_eq!(r.json[0]["cover_id"], beach_id);
    assert!(r.json[0]["cover_thumbhash"].is_string());
    let r = send(
        &app,
        "GET",
        &format!("/api/photos?album_id={album}"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.json["total"], 1);

    // Another adult never sees a private photo.
    let r = send(&app, "GET", "/api/photos", Some(&ana), None).await;
    assert_eq!(r.json["total"], 1);
    let (s, _, _) = get_raw(&app, &ana, &format!("/api/photos/{me_id}/thumbnail")).await;
    assert_eq!(s, 404);

    // Sharing it with the family moves it; deleting the album keeps the photos.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/photos/{me_id}"),
        Some(&t),
        Some(json!({"space": "family"})),
    )
    .await;
    assert_eq!(owner_of(&app, &t, &r.json).await, Value::Null);
    let r = send(&app, "GET", "/api/photos", Some(&ana), None).await;
    assert_eq!(r.json["total"], 2);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/albums/{album}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/photos/{beach_id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let r = send(&app, "GET", "/api/photos", Some(&t), None).await;
    assert_eq!(r.json["total"], 1);
    let (files,): (i64,) = sqlx::query_as("SELECT count(*) FROM files")
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(
        files, 2,
        "the deleted photo's original and thumbnail are released"
    );

    // Turned off, Photos answers 404.
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&t),
        Some(json!({
            "enabled": ["documents", "calendar"]
        })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(&app, "GET", "/api/photos", Some(&t), None).await;
    assert_eq!(r.status, 404);
}

/// A fake Ollama that reads every file as a confident photo.
async fn photo_reader() -> String {
    let content = json!({
        "kind": "photo", "title": "Beach day", "date": "", "tags": ["holidays"],
        "summary": "Two children on a beach.", "text": "", "confidence": 0.95,
        "money": {"payee": "", "amount": 0, "currency": "", "due_date": "", "reference": "", "iban": ""}
    })
    .to_string();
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
async fn inbox_photos_go_to_photos(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let worker = homy_api::worker::worker(&state);

    // Without AI, the member files it from review into their own space.
    let (s, item) = multipart(
        &app,
        &t,
        "/api/inbox",
        "kids.jpg",
        "image/jpeg",
        &jpeg(64, 48, None),
        &[],
    )
    .await;
    assert_eq!(s, 201, "{item:?}");
    while worker.run_once().await.unwrap() {}
    let id = item["id"].as_str().unwrap();
    let r = send(
        &app,
        "POST",
        &format!("/api/inbox/{id}/file"),
        Some(&t),
        Some(json!({
            "target": "photo", "space": "mine"
        })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["filed_as"], "photo");
    let photo = r.json["filed_id"].as_str().unwrap().to_string();
    while worker.run_once().await.unwrap() {}
    let r = send(&app, "GET", &format!("/api/photos/{photo}"), Some(&t), None).await;
    assert_eq!(r.json["status"], "ready");
    assert!(owner_of(&app, &t, &r.json).await.is_string());

    // A PDF cannot go to Photos.
    let (_, pdf) = multipart(
        &app,
        &t,
        "/api/inbox",
        "a.pdf",
        "application/pdf",
        b"%PDF-1.4",
        &[],
    )
    .await;
    while worker.run_once().await.unwrap() {}
    let pid = pdf["id"].as_str().unwrap();
    let r = send(
        &app,
        "POST",
        &format!("/api/inbox/{pid}/file"),
        Some(&t),
        Some(json!({"target": "photo"})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);

    // With AI, a photo above the member's threshold is filed to Photos by itself.
    use_ollama(&app, &t, &photo_reader().await).await;
    accept_from(&app, &t, Some(90)).await;
    let (_, item) = multipart(
        &app,
        &t,
        "/api/inbox",
        "beach.jpg",
        "image/jpeg",
        &jpeg(80, 60, None),
        &[],
    )
    .await;
    while worker.run_once().await.unwrap() {}
    let r = send(
        &app,
        "GET",
        &format!("/api/inbox/{}", item["id"].as_str().unwrap()),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["status"], "filed", "{:?}", r.json);
    assert_eq!(r.json["filed_as"], "photo");
    let r = send(&app, "GET", "/api/photos", Some(&t), None).await;
    assert_eq!(r.json["total"], 2);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn heic_photos_are_shown_as_jpeg_and_downloaded_as_heic(db: PgPool) {
    let heic = include_bytes!("../../../homy-core/fixtures/sample.heic");
    if homy_core::heif::to_jpeg(heic).is_err() && std::env::var_os("CI").is_none() {
        return eprintln!("skipped: no HEIC converter on this machine");
    }
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    // Browsers often send HEIC without a type: the extension decides.
    let (s, p) = multipart(
        &app,
        &t,
        "/api/photos",
        "IMG_0001.HEIC",
        "application/octet-stream",
        heic,
        &[],
    )
    .await;
    assert_eq!(s, 201, "{p:?}");
    assert_eq!(p["mime"], "image/heic");
    let id = p["id"].as_str().unwrap();

    let worker = homy_api::worker::worker(&state);
    while worker.run_once().await.unwrap() {}
    let r = send(&app, "GET", &format!("/api/photos/{id}"), Some(&t), None).await;
    assert_eq!(r.json["status"], "ready", "{:?}", r.json);
    assert_eq!(
        (r.json["width"].as_i64(), r.json["height"].as_i64()),
        (Some(96), Some(64))
    );

    // Shown as JPEG; the thumbnail too; downloaded as the original HEIC.
    for uri in [
        format!("/api/photos/{id}/file"),
        format!("/api/photos/{id}/thumbnail"),
    ] {
        let (s, ct, bytes) = get_raw(&app, &t, &uri).await;
        assert_eq!((s, ct.as_str()), (200, "image/jpeg"), "{uri}");
        image::load_from_memory(&bytes).unwrap();
    }
    let (s, ct, bytes) = get_raw(&app, &t, &format!("/api/photos/{id}/file?download=true")).await;
    assert_eq!(
        (s, ct.as_str(), bytes.as_slice()),
        (200, "image/heic", &heic[..])
    );

    // Deleting it releases the preview with the rest.
    let r = send(&app, "DELETE", &format!("/api/photos/{id}"), Some(&t), None).await;
    assert!(r.status < 300, "{:?}", r.json);
    let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM files")
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn on_this_day_shows_earlier_years(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let ana = member(&app, &t, "ana@example.com").await;
    let mut ids = Vec::new();
    for (name, date, space) in [
        ("two-years.jpg", "2024:07:14 10:00:00", "family"),
        ("last-year.jpg", "2025:07:14 23:30:00", "family"),
        ("this-year.jpg", "2026:07:14 09:00:00", "family"),
        ("other-day.jpg", "2025:07:15 09:00:00", "family"),
        ("private.jpg", "2023:07:14 09:00:00", "mine"),
    ] {
        let (s, p) = multipart(
            &app,
            &t,
            "/api/photos",
            name,
            "image/jpeg",
            &jpeg(40, 30, Some(exif_block(date, 1))),
            &[("space", space)],
        )
        .await;
        assert_eq!(s, 201, "{p:?}");
        ids.push(p["id"].as_str().unwrap().to_string());
    }
    let worker = homy_api::worker::worker(&state);
    while worker.run_once().await.unwrap() {}

    let names = |json: &Value| -> Vec<String> {
        json.as_array()
            .unwrap()
            .iter()
            .map(|p| p["filename"].as_str().unwrap().to_string())
            .collect()
    };
    let r = send(
        &app,
        "GET",
        "/api/photos/on-this-day?today=2026-07-14",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(
        names(&r.json),
        ["last-year.jpg", "two-years.jpg", "private.jpg"]
    );
    // Another member doesn't see the owner's private photo.
    let r = send(
        &app,
        "GET",
        "/api/photos/on-this-day?today=2026-07-14",
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(names(&r.json), ["last-year.jpg", "two-years.jpg"]);
    // Dates are read in the member's time zone: 23:30 UTC is already the 15th in Zurich.
    send(
        &app,
        "PATCH",
        "/api/me/preferences",
        Some(&ana),
        Some(json!({"time_zone": "Europe/Zurich"})),
    )
    .await;
    let r = send(
        &app,
        "GET",
        "/api/photos/on-this-day?today=2026-07-15",
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(names(&r.json), ["other-day.jpg", "last-year.jpg"]);
}

/// The sections of the timeline are exactly what the list returns, cut by day, month or year.
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn sections_match_the_timeline(db: PgPool) {
    let (app, _) = test_app_with_state(db.clone(), &[("HOMY_ALLOW_SIGNUP", "true")]);
    let t = owner(&app).await;
    let ana = member(&app, &t, "ana@example.com").await;
    let mut ids = Vec::new();
    for (name, space, taken) in [
        // Midnight on 1 June in Zurich is still May in UTC.
        ("june.jpg", "family", "2024-05-31T22:30:00Z"),
        ("may.jpg", "family", "2024-05-31T21:30:00Z"),
        ("mine.jpg", "mine", "2024-05-02T10:00:00Z"),
        ("old.jpg", "family", "2019-12-31T12:00:00Z"),
    ] {
        let (s, p) = multipart(
            &app,
            &t,
            "/api/photos",
            name,
            "image/jpeg",
            &jpeg(30, 40 + ids.len() as u32, None),
            &[("space", space)],
        )
        .await;
        assert_eq!(s, 201, "{p:?}");
        let id = p["id"].as_str().unwrap().to_string();
        sqlx::query("UPDATE photos SET taken_at = $2::timestamptz WHERE id = $1::uuid")
            .bind(&id)
            .bind(taken)
            .execute(&db)
            .await
            .unwrap();
        ids.push(id);
    }
    sqlx::query("UPDATE photos SET kind = 'video' WHERE id = $1::uuid")
        .bind(&ids[3])
        .execute(&db)
        .await
        .unwrap();
    let get = async |who: &str, query: &str| {
        let uri = format!("/api/photos/sections?{query}");
        let r = send(&app, "GET", &uri, Some(who), None).await;
        assert_eq!(r.status, 200, "{:?}", r.json);
        r.json
    };

    assert_eq!(
        get(&t, "tz=Europe/Zurich").await,
        json!([
            {"key": "2024-06", "count": 1, "videos": 0},
            {"key": "2024-05", "count": 2, "videos": 0},
            {"key": "2019-12", "count": 1, "videos": 1},
        ])
    );
    // Without a time zone (or with an unknown one), the days are UTC's.
    for query in ["", "tz=Mars/Base"] {
        assert_eq!(
            get(&t, query).await[0],
            json!({"key": "2024-05", "count": 3, "videos": 0})
        );
    }
    assert_eq!(
        get(&t, "group=year&oldest_first=true").await,
        json!([
            {"key": "2019", "count": 1, "videos": 1},
            {"key": "2024", "count": 3, "videos": 0},
        ])
    );
    assert_eq!(
        get(&t, "group=day&tz=Europe/Zurich").await[0]["key"],
        "2024-06-01"
    );

    // Another member's own photos never count, nor another household's.
    let total = |s: &Value| -> i64 {
        s.as_array()
            .unwrap()
            .iter()
            .map(|x| x["count"].as_i64().unwrap())
            .sum()
    };
    assert_eq!(total(&get(&ana, "").await), 3);
    let other = register(&app, "other@example.com", None).await;
    assert_eq!(other.status, 201, "{:?}", other.json);
    let other = other.json["token"].as_str().unwrap().to_string();
    assert_eq!(get(&other, "").await, json!([]));

    // The same filters as the list.
    let r = send(
        &app,
        "POST",
        "/api/albums",
        Some(&t),
        Some(json!({"name": "Summer", "space": "family"})),
    )
    .await;
    let album = r.json["id"].as_str().unwrap().to_string();
    let uri = format!("/api/albums/{album}/photos");
    let r = send(
        &app,
        "POST",
        &uri,
        Some(&t),
        Some(json!({"photo_ids": [ids[0], ids[3]]})),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    for query in [
        format!("album_id={album}"),
        "space=mine".into(),
        "space=family".into(),
        "month=2024-05".into(),
        "hide_documents=true".into(),
    ] {
        let list = send(&app, "GET", &format!("/api/photos?{query}"), Some(&t), None).await;
        assert_eq!(
            total(&get(&t, &query).await),
            list.json["total"].as_i64().unwrap(),
            "{query}"
        );
    }
    let uri = format!("/api/photos/sections?album_id={}", uuid::Uuid::nil());
    assert_eq!(send(&app, "GET", &uri, Some(&t), None).await.status, 404);
    let r = send(
        &app,
        "GET",
        "/api/photos/sections?month=May",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 400);
}
