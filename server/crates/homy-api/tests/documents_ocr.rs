//! Reading scans on the server with the real PaddleOCR models, with no AI provider at all. Runs
//! when `HOMY_TEST_OCR_DIR` names a folder with `det.onnx`, `rec.onnx`, `dict.txt` (from the
//! built-in catalog's sources) and `facture-tilt.jpg`, a photo of a French invoice.

mod common;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::path::Path;

/// A catalog with one OCR model whose files are the ones in `dir`.
fn catalog(dir: &Path) -> std::path::PathBuf {
    let files: Vec<Value> = ["det.onnx", "rec.onnx", "dict.txt"]
        .iter()
        .map(|name| {
            let bytes = std::fs::read(dir.join(name)).unwrap();
            json!({
                "name": name,
                "url": format!("file://{}", dir.join(name).display()),
                "sha256": hex(&Sha256::digest(&bytes)),
                "size": bytes.len(),
            })
        })
        .collect();
    let c = json!({"models": [{
        "id": "ocr", "name": "OCR", "description": "", "capabilities": ["ocr"],
        "license": "Apache-2.0", "license_url": "", "commercial_use": true, "source": "",
        "files": files,
    }]});
    let path = std::env::temp_dir().join(format!("homy-ocr-catalog-{}.json", uuid::Uuid::new_v4()));
    std::fs::write(&path, c.to_string()).unwrap();
    path
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

async fn upload(app: &Router, token: &str, name: &str, mime: &str, bytes: &[u8]) -> Value {
    let b = "homyboundary";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
         Content-Type: {mime}\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post("/api/documents")
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    assert_eq!(status, 201);
    serde_json::from_slice(&bytes).unwrap()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_photographed_invoice_is_read_on_the_server(db: PgPool) {
    let Ok(dir) = std::env::var("HOMY_TEST_OCR_DIR") else {
        return;
    };
    let dir = Path::new(&dir).canonicalize().unwrap();
    let catalog = catalog(&dir);
    let data = std::env::temp_dir().join(format!("homy-ocr-{}", uuid::Uuid::new_v4()));
    let (app, state) = test_app_with_state(
        db,
        &[
            ("HOMY_MODEL_CATALOG", catalog.to_str().unwrap()),
            ("HOMY_DATA_DIR", data.to_str().unwrap()),
        ],
    );
    let t = owner(&app).await;
    ai_off(&app, &t).await;

    let r = send(&app, "PUT", "/api/instance/models/ocr", Some(&t), None).await;
    assert_eq!(r.status, 202, "{:?}", r.json);
    for _ in 0..200 {
        let r = send(&app, "GET", "/api/instance/models", Some(&t), None).await;
        let m = r.json["models"][0].clone();
        if m["status"] == "ready" {
            break;
        }
        assert_ne!(m["status"], "failed", "{m:?}");
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let r = send(
        &app,
        "PUT",
        "/api/ai/capabilities/document_text",
        Some(&t),
        Some(json!({"source": "local", "model_id": "ocr"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);

    let photo = std::fs::read(dir.join("facture-tilt.jpg")).unwrap();
    let doc = upload(&app, &t, "IMG_2041.jpg", "image/jpeg", &photo).await;
    let worker = homy_api::worker::worker(&state);
    while worker.run_once().await.unwrap() {}

    let id = doc["id"].as_str().unwrap();
    let d = send(&app, "GET", &format!("/api/documents/{id}"), Some(&t), None).await;
    assert_eq!(d.json["status"], "indexed");
    let text = d.json["content_text"].as_str().unwrap();
    assert!(text.contains("Montant à payer : CHF 84.50"), "{text}");
    let r = send(&app, "GET", "/api/documents?q=échéance", Some(&t), None).await;
    assert_eq!(r.json["total"], 1, "{:?}", r.json);
    assert!(
        r.json["items"][0]["snippet"]
            .as_str()
            .unwrap()
            .contains("31.12.2026")
    );

    // A scanned photo (straightened and cleaned into a PDF with no text layer) is read too.
    let scan = send(&app, "POST", "/api/scans", Some(&t), None).await;
    let scan = scan.json["id"].as_str().unwrap();
    let fixture = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../homy-core/tests/fixtures/scan/invoice-photo.jpg"
    ))
    .unwrap();
    let b = "homyboundary";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"p.jpg\"\r\n\
         Content-Type: image/jpeg\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(&fixture);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post(format!("/api/scans/{scan}/pages"))
        .header("authorization", format!("Bearer {t}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    assert_eq!(send_raw(&app, req).await.0, 201);
    let doc = send(
        &app,
        "POST",
        &format!("/api/scans/{scan}/finish"),
        Some(&t),
        Some(json!({})),
    )
    .await;
    assert_eq!(doc.status, 201, "{:?}", doc.json);
    while worker.run_once().await.unwrap() {}
    let id = doc.json["id"].as_str().unwrap();
    let d = send(&app, "GET", &format!("/api/documents/{id}"), Some(&t), None).await;
    let text = d.json["content_text"].as_str().unwrap();
    assert!(text.contains("Montant à payer : CHF 84.50"), "{text}");

    let _ = std::fs::remove_dir_all(&data);
    let _ = std::fs::remove_file(&catalog);
}
