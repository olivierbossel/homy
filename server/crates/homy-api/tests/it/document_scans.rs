use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// A photo of an invoice on a table, taken at an angle, with a shadow.
fn photo() -> Vec<u8> {
    std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../homy-core/tests/fixtures/scan/invoice-photo.jpg"
    ))
    .unwrap()
}

/// A blank page: no outline to find.
fn blank() -> Vec<u8> {
    let img = image::RgbImage::from_pixel(300, 400, image::Rgb([245, 245, 245]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

async fn add_page(app: &Router, token: &str, scan: &str, mime: &str, bytes: &[u8]) -> TestResponse {
    let boundary = "homyboundary";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"page\"\r\nContent-Type: {mime}\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let req = Request::post(format!("/api/scans/{scan}/pages"))
        .header("authorization", format!("Bearer {token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    TestResponse {
        status,
        json: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    }
}

async fn get_bytes(app: &Router, token: &str, uri: &str) -> (u16, String, Vec<u8>) {
    let req = Request::get(uri)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    send_raw(app, req).await
}

fn ids(scan: &Value) -> Vec<String> {
    scan["pages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn photos_become_one_pdf_document(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let scan = send(&app, "POST", "/api/scans", Some(&t), None).await;
    assert_eq!(scan.status, 201, "{:?}", scan.json);
    let id = scan.json["id"].as_str().unwrap().to_string();

    // The invoice's outline is found; a blank page keeps the whole photo.
    let first = add_page(&app, &t, &id, "image/jpeg", &photo()).await;
    assert_eq!(first.status, 201, "{:?}", first.json);
    assert_eq!(first.json["detected"], true);
    assert_eq!(first.json["ord"], 0);
    assert_eq!(first.json["mode"], "auto");
    let x = first.json["corners"][0]["x"].as_f64().unwrap();
    assert!((0.28..0.35).contains(&x), "top left x {x}");
    let second = add_page(&app, &t, &id, "image/png", &blank()).await;
    assert_eq!(second.status, 201, "{:?}", second.json);
    assert_eq!(second.json["detected"], false);
    assert_eq!(second.json["corners"][2], json!({"x": 1.0, "y": 1.0}));
    let (p1, p2) = (
        first.json["id"].as_str().unwrap().to_string(),
        second.json["id"].as_str().unwrap().to_string(),
    );

    // Not a photo.
    let r = add_page(&app, &t, &id, "text/plain", b"hello").await;
    assert_eq!(r.status, 400, "{:?}", r.json);

    // Move the blank page first, then back; turn it; corners must make a page.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/scans/{id}/pages/{p2}"),
        Some(&t),
        Some(json!({"ord": 0})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let scan = send(&app, "GET", &format!("/api/scans/{id}"), Some(&t), None).await;
    assert_eq!(ids(&scan.json), [p2.clone(), p1.clone()]);
    let r = send(
        &app,
        "PATCH",
        &format!("/api/scans/{id}/pages/{p2}"),
        Some(&t),
        Some(json!({"ord": 5, "rotation": 90, "mode": "bw"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["rotation"], 90);
    assert_eq!(r.json["mode"], "bw");
    assert_eq!(r.json["version"], 3);
    let scan = send(&app, "GET", &format!("/api/scans/{id}"), Some(&t), None).await;
    assert_eq!(ids(&scan.json), [p1.clone(), p2.clone()]);
    let twisted = json!([{"x": 0, "y": 0}, {"x": 1, "y": 1}, {"x": 1, "y": 0}, {"x": 0, "y": 1}]);
    let r = send(
        &app,
        "PATCH",
        &format!("/api/scans/{id}/pages/{p1}"),
        Some(&t),
        Some(json!({"corners": twisted})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    let r = send(
        &app,
        "PATCH",
        &format!("/api/scans/{id}/pages/{p1}"),
        Some(&t),
        Some(json!({"rotation": 45})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);

    // Previews show the finished page: the turned blank page is landscape now.
    let (status, mime, bytes) =
        get_bytes(&app, &t, &format!("/api/scans/{id}/pages/{p2}/image")).await;
    assert_eq!((status, mime.as_str()), (200, "image/jpeg"));
    let preview = image::load_from_memory(&bytes).unwrap();
    assert!(preview.width() > preview.height());
    let (status, _, bytes) = get_bytes(
        &app,
        &t,
        &format!("/api/scans/{id}/pages/{p1}/image?kind=photo"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(image::load_from_memory(&bytes).unwrap().width(), 1600);

    // A third page, dropped again.
    let third = add_page(&app, &t, &id, "image/png", &blank()).await;
    let p3 = third.json["id"].as_str().unwrap();
    let r = send(
        &app,
        "DELETE",
        &format!("/api/scans/{id}/pages/{p3}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);

    // Saving makes one two-page PDF document and closes the scan.
    let doc = send(
        &app,
        "POST",
        &format!("/api/scans/{id}/finish"),
        Some(&t),
        Some(json!({"title": "Facture électricité", "tags": ["energy"]})),
    )
    .await;
    assert_eq!(doc.status, 201, "{:?}", doc.json);
    assert_eq!(doc.json["title"], "Facture électricité");
    assert_eq!(doc.json["mime"], "application/pdf");
    assert_eq!(doc.json["tags"], json!(["energy"]));
    let doc_id = doc.json["id"].as_str().unwrap();
    let (status, _, pdf) = get_bytes(&app, &t, &format!("/api/documents/{doc_id}/file")).await;
    assert_eq!(status, 200);
    assert!(pdf.starts_with(b"%PDF"));
    assert_eq!(pdf.windows(12).filter(|w| w == b"/Type /Page ").count(), 2);
    let r = send(&app, "GET", &format!("/api/scans/{id}"), Some(&t), None).await;
    assert_eq!(r.status, 404);
    assert!(!state.config.data_dir.join("scans").join(&id).exists());

    // An empty scan can't be saved.
    let empty = send(&app, "POST", "/api/scans", Some(&t), None).await;
    let e = empty.json["id"].as_str().unwrap();
    let r = send(
        &app,
        "POST",
        &format!("/api/scans/{e}/finish"),
        Some(&t),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_scan_is_its_members_and_expires(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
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

    let scan = send(&app, "POST", "/api/scans", Some(&t), None).await;
    let id = scan.json["id"].as_str().unwrap().to_string();
    let page = add_page(&app, &t, &id, "image/png", &blank()).await;
    let p = page.json["id"].as_str().unwrap().to_string();

    // Another member of the household sees nothing of it.
    let r = send(&app, "GET", &format!("/api/scans/{id}"), Some(&ana), None).await;
    assert_eq!(r.status, 404);
    let r = add_page(&app, &ana, &id, "image/png", &blank()).await;
    assert_eq!(r.status, 404);
    let (status, _, _) = get_bytes(&app, &ana, &format!("/api/scans/{id}/pages/{p}/image")).await;
    assert_eq!(status, 404);
    let r = send(
        &app,
        "POST",
        &format!("/api/scans/{id}/finish"),
        Some(&ana),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, 404);

    // With the Documents app off, scanning is gone too.
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&t),
        Some(json!({"enabled": []})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(&app, "GET", &format!("/api/scans/{id}"), Some(&t), None).await;
    assert_eq!(r.status, 404);
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&t),
        Some(json!({"enabled": ["documents"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);

    // A day after its last change, the scan and its photos are thrown away.
    sqlx::query("UPDATE scans SET expires_at = now() - interval '1 minute'")
        .execute(&db)
        .await
        .unwrap();
    let r = send(&app, "GET", &format!("/api/scans/{id}"), Some(&t), None).await;
    assert_eq!(r.status, 404);
    let n = homy_core::documents::scans::purge_expired(&state.db, &state.storage)
        .await
        .unwrap();
    assert_eq!(n, 1);
    assert!(!state.config.data_dir.join("scans").join(&id).exists());
}
