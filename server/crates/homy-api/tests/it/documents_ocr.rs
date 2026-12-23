//! Reading scans on the server with the real PaddleOCR models, with no AI provider at all. Runs
//! when `HOMY_TEST_OCR_DIR` names a folder with `det.onnx`, `rec.onnx`, `dict.txt` (from the
//! built-in catalog's sources) and `facture-tilt.jpg`, a photo of a French invoice.

use crate::common;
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

/// A scan Homy made gets the text read on it as its PDF's text layer, so other PDF viewers can
/// search it; a second reading finds that layer and leaves the file alone. Needs only the models.
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_scan_gets_a_text_layer_other_viewers_can_search(db: PgPool) {
    let Ok(dir) = std::env::var("HOMY_TEST_OCR_DIR") else {
        return;
    };
    let dir = Path::new(&dir).canonicalize().unwrap();
    let catalog = catalog(&dir);
    let data = std::env::temp_dir().join(format!("homy-ocr-{}", uuid::Uuid::new_v4()));
    let (app, state) = test_app_with_state(
        db.clone(),
        &[
            ("HOMY_MODEL_CATALOG", catalog.to_str().unwrap()),
            ("HOMY_DATA_DIR", data.to_str().unwrap()),
        ],
    );
    let t = owner(&app).await;
    ai_off(&app, &t).await;
    let r = send(&app, "PUT", "/api/instance/models/ocr", Some(&t), None).await;
    assert_eq!(r.status, 202, "{:?}", r.json);
    for _ in 0..600 {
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
    let id = doc.json["id"].as_str().unwrap().to_string();
    let file_of = || {
        let db = db.clone();
        let id = id.clone();
        async move {
            sqlx::query_scalar::<_, uuid::Uuid>("SELECT file_id FROM documents WHERE id = $1::uuid")
                .bind(id)
                .fetch_one(&db)
                .await
                .unwrap()
        }
    };
    let before = file_of().await;
    let download = || async {
        let req = Request::get(format!("/api/documents/{id}/file"))
            .header("authorization", format!("Bearer {t}"))
            .body(Body::empty())
            .unwrap();
        let (status, _, bytes) = send_raw(&app, req).await;
        assert_eq!(status, 200);
        bytes
    };
    let scanned = download().await;
    assert!(homy_core::scan::pdf::is_scan(&scanned));
    assert!(
        homy_core::reader::pdf_text(scanned.into())
            .await
            .trim()
            .is_empty()
    );

    let worker = homy_api::worker::worker(&state);
    while worker.run_once().await.unwrap() {}

    // The file now carries what was read, and is still a Homy scan of one page.
    let after = file_of().await;
    assert_ne!(after, before);
    let pdf = download().await;
    let pages = homy_core::scan::pdf::parse(&pdf).unwrap();
    assert_eq!(pages.len(), 1);
    let layer = homy_core::reader::pdf_text(pdf.into()).await;
    assert!(layer.contains("84.50"), "{layer}");
    let d = send(&app, "GET", &format!("/api/documents/{id}"), Some(&t), None).await;
    assert!(d.json["content_text"].as_str().unwrap().contains("84.50"));
    // The first file is gone.
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM files WHERE id = $1")
        .bind(before)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(left, 0);

    // Reading it again finds the layer: the file stays.
    let hid: uuid::Uuid =
        sqlx::query_scalar("SELECT household_id FROM documents WHERE id = $1::uuid")
            .bind(&id)
            .fetch_one(&db)
            .await
            .unwrap();
    homy_jobs::enqueue(
        &db,
        homy_jobs::NewJob::new(
            homy_core::documents::INDEX_JOB,
            json!({ "document_id": id }),
        )
        .household(hid),
    )
    .await
    .unwrap();
    while worker.run_once().await.unwrap() {}
    assert_eq!(file_of().await, after);

    let _ = std::fs::remove_dir_all(&data);
    let _ = std::fs::remove_file(&catalog);
}

/// A scan as Homy wrote them before its scans were marked: images only, no producer.
fn unmarked_scan(pages: &[homy_core::scan::pdf::Page]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |out: &mut Vec<u8>, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
    let kids: String = (0..pages.len())
        .map(|i| format!("{} 0 R ", 3 + 3 * i))
        .collect();
    object(
        &mut out,
        format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()).as_bytes(),
    );
    for (i, p) in pages.iter().enumerate() {
        let scale = 842.0 / p.width.max(p.height) as f32;
        let (w, h) = (p.width as f32 * scale, p.height as f32 * scale);
        object(
            &mut out,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {h:.2}] \
                 /Resources << /XObject << /Im0 {} 0 R >> >> /Contents {} 0 R >>",
                4 + 3 * i,
                5 + 3 * i
            )
            .as_bytes(),
        );
        let mut img = format!(
            "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /{} \
             /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            p.width,
            p.height,
            if p.gray { "DeviceGray" } else { "DeviceRGB" },
            p.jpeg.len()
        )
        .into_bytes();
        img.extend_from_slice(&p.jpeg);
        img.extend_from_slice(b"\nendstream");
        object(&mut out, &img);
        let draw = format!("q {w:.2} 0 0 {h:.2} 0 0 cm /Im0 Do Q");
        object(
            &mut out,
            format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len()).as_bytes(),
        );
    }
    let xref = out.len();
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
    for o in &offsets {
        table.push_str(&format!("{o:010} 00000 n \n"));
    }
    table.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        offsets.len() + 1
    ));
    out.extend_from_slice(table.as_bytes());
    out
}

/// Scans stored before the text layer get it once the household reads with the local OCR;
/// other PDFs stay as they are.
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn older_scans_get_their_text_layer_in_the_background(db: PgPool) {
    let Ok(dir) = std::env::var("HOMY_TEST_OCR_DIR") else {
        return;
    };
    let dir = Path::new(&dir).canonicalize().unwrap();
    let catalog = catalog(&dir);
    let data = std::env::temp_dir().join(format!("homy-ocr-{}", uuid::Uuid::new_v4()));
    let (app, state) = test_app_with_state(
        db.clone(),
        &[
            ("HOMY_MODEL_CATALOG", catalog.to_str().unwrap()),
            ("HOMY_DATA_DIR", data.to_str().unwrap()),
        ],
    );
    let t = owner(&app).await;
    ai_off(&app, &t).await;
    let worker = homy_api::worker::worker(&state);

    // Stored while nothing read text: an old, unmarked scan, and a PDF from elsewhere.
    let fixture = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../homy-core/tests/fixtures/scan/invoice-photo.jpg"
    ))
    .unwrap();
    let pages = homy_core::scan::pdf::parse(
        &homy_core::documents::scans::photo_to_pdf(
            &fixture,
            "image/jpeg",
            homy_core::scan::Mode::Gray,
        )
        .unwrap(),
    )
    .unwrap();
    let old = unmarked_scan(&pages);
    assert!(!homy_core::scan::pdf::is_scan(&old));
    let other =
        b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n";
    let scan = upload(
        &app,
        &t,
        "Scan 2026-11-02 09.14.pdf",
        "application/pdf",
        &old,
    )
    .await;
    let elsewhere = upload(&app, &t, "notice.pdf", "application/pdf", other).await;
    while worker.run_once().await.unwrap() {}
    let file_of = |id: String| {
        let db = db.clone();
        async move {
            sqlx::query_scalar::<_, uuid::Uuid>("SELECT file_id FROM documents WHERE id = $1::uuid")
                .bind(id)
                .fetch_one(&db)
                .await
                .unwrap()
        }
    };
    let (scan, elsewhere) = (
        scan["id"].as_str().unwrap().to_string(),
        elsewhere["id"].as_str().unwrap().to_string(),
    );
    let (scan_file, other_file) = (
        file_of(scan.clone()).await,
        file_of(elsewhere.clone()).await,
    );

    // The household starts reading with the local OCR: the check runs in the background.
    let r = send(&app, "PUT", "/api/instance/models/ocr", Some(&t), None).await;
    assert_eq!(r.status, 202, "{:?}", r.json);
    for _ in 0..600 {
        let r = send(&app, "GET", "/api/instance/models", Some(&t), None).await;
        if r.json["models"][0]["status"] == "ready" {
            break;
        }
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
    let queued: i64 =
        sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind = 'documents.text_layers'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(queued >= 1);
    while worker.run_once().await.unwrap() {}

    assert_ne!(file_of(scan.clone()).await, scan_file);
    let req = Request::get(format!("/api/documents/{scan}/file"))
        .header("authorization", format!("Bearer {t}"))
        .body(Body::empty())
        .unwrap();
    let (_, _, pdf) = send_raw(&app, req).await;
    assert!(homy_core::scan::pdf::is_scan(&pdf));
    let layer = homy_core::reader::pdf_text(pdf.into()).await;
    assert!(layer.contains("84.50"), "{layer}");
    assert_eq!(file_of(elsewhere.clone()).await, other_file);
    let unchecked: i64 =
        sqlx::query_scalar("SELECT count(*) FROM documents WHERE NOT text_layer_checked")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(unchecked, 0);
    // Nothing is left to check: nothing more is queued.
    homy_core::documents::text_layers::backfill(&db, state_household(&app, &t).await)
        .await
        .unwrap();
    assert!(!worker.run_once().await.unwrap());

    let _ = std::fs::remove_dir_all(&data);
    let _ = std::fs::remove_file(&catalog);
}

async fn state_household(app: &Router, t: &str) -> uuid::Uuid {
    let me = send(app, "GET", "/api/me", Some(t), None).await;
    me.json["households"][0]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap()
}
