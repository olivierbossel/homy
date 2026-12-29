use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

fn qr_payload(amount: &str) -> String {
    [
        "SPC",
        "0200",
        "1",
        "CH4431999123000889012",
        "S",
        "Services Industriels de Lausanne",
        "Place Chauderon",
        "23",
        "1003",
        "Lausanne",
        "CH",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        amount,
        "CHF",
        "S",
        "Claire Demo",
        "Rue du Lac",
        "12",
        "1003",
        "Lausanne",
        "CH",
        "QRR",
        "210000000003139471430009017",
        "Electricité 4e trimestre",
        "EPD",
    ]
    .join("\n")
}

fn qr_png(payload: &str) -> Vec<u8> {
    let code = qrcode::QrCode::with_error_correction_level(payload, qrcode::EcLevel::M).unwrap();
    let img = code
        .render::<image::Luma<u8>>()
        .module_dimensions(4, 4)
        .build();
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageLuma8(img)
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

async fn to_inbox(app: &Router, token: &str, name: &str, mime: &str, bytes: &[u8]) -> Value {
    let b = "homyboundary";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: {mime}\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post("/api/inbox")
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    assert_eq!(status, 201);
    serde_json::from_slice(&bytes).unwrap()
}

async fn new_invoice(app: &Router, t: &str, body: Value) -> Value {
    let r = send(app, "POST", "/api/invoices", Some(t), Some(body)).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn track_pay_and_summarise(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let overdue = new_invoice(
        &app,
        &t,
        json!({"payee":"Romande Energie","amount_minor":12000,"due_date":"2026-12-01"}),
    )
    .await;
    let soon = new_invoice(&app, &t, json!({"payee":"Swisscom","amount_minor":8450,"due_date":"2026-12-24","iban":"ch4431999123000889012"})).await;
    new_invoice(
        &app,
        &t,
        json!({"payee":"Assura","amount_minor":41230,"due_date":"2027-02-01"}),
    )
    .await;
    new_invoice(
        &app,
        &t,
        json!({"payee":"Hotel","amount_minor":30000,"currency":"eur"}),
    )
    .await;
    assert_eq!(soon["currency"], "CHF");
    assert_eq!(soon["iban"], "CH44 3199 9123 0008 8901 2");

    let s = send(
        &app,
        "GET",
        "/api/invoices/summary?today=2026-12-22",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(s.json["overdue"], 1);
    assert_eq!(s.json["due_soon"], 1);
    assert_eq!(s.json["open_count"], 4);
    assert_eq!(s.json["open_total"], json!({"CHF": 61680, "EUR": 30000}));
    assert_eq!(s.json["next"][0]["payee"], "Romande Energie");
    assert_eq!(s.json["next"][3]["payee"], "Hotel"); // undated last

    let id = overdue["id"].as_str().unwrap();
    let r = send(
        &app,
        "POST",
        &format!("/api/invoices/{id}/pay"),
        Some(&t),
        Some(json!({"paid_on":"2026-12-20"})),
    )
    .await;
    assert_eq!(r.json["status"], "paid");
    assert_eq!(r.json["paid_on"], "2026-12-20");
    let paid = send(&app, "GET", "/api/invoices?status=paid", Some(&t), None).await;
    assert_eq!(paid.json["total"], 1);
    let open = send(&app, "GET", "/api/invoices", Some(&t), None).await;
    assert_eq!(open.json["total"], 3);
    let r = send(
        &app,
        "POST",
        &format!("/api/invoices/{id}/reopen"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(
        (r.json["status"].clone(), r.json["paid_on"].clone()),
        (json!("open"), Value::Null)
    );

    let found = send(
        &app,
        "GET",
        "/api/invoices?status=all&q=swiss",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(found.json["total"], 1);

    let sid = soon["id"].as_str().unwrap();
    let r = send(
        &app,
        "PATCH",
        &format!("/api/invoices/{sid}"),
        Some(&t),
        Some(json!({"due_date": null, "notes": "autopay"})),
    )
    .await;
    assert_eq!(r.json["due_date"], Value::Null);
    assert_eq!(r.json["notes"], "autopay");
    assert_eq!(
        send(
            &app,
            "PATCH",
            &format!("/api/invoices/{sid}"),
            Some(&t),
            Some(json!({"status":"paid"}))
        )
        .await
        .status,
        400
    );
    assert_eq!(
        send(
            &app,
            "DELETE",
            &format!("/api/invoices/{sid}"),
            Some(&t),
            None
        )
        .await
        .status,
        204
    );
    assert_eq!(
        send(&app, "GET", &format!("/api/invoices/{sid}"), Some(&t), None)
            .await
            .status,
        404
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn invoice_validation(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    for body in [
        json!({"payee":"X","amount_minor":-1}),
        json!({"payee":"X","amount_minor":1,"currency":"CHFF"}),
        json!({"payee":"  ","amount_minor":1}),
    ] {
        assert_eq!(
            send(&app, "POST", "/api/invoices", Some(&t), Some(body))
                .await
                .status,
            400
        );
    }
    let r = send(
        &app,
        "POST",
        "/api/qr-bill/parse",
        Some(&t),
        Some(json!({"payload": qr_payload("84.50")})),
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["amount_minor"], 8450);
    assert_eq!(r.json["reference"], "21 00000 00003 13947 14300 09017");
    let r = send(
        &app,
        "POST",
        "/api/qr-bill/parse",
        Some(&t),
        Some(json!({"payload": "hello"})),
    )
    .await;
    assert_eq!(r.status, 400);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn qr_bill_photo_becomes_an_invoice_without_ai(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[("HOMY_AI_PROVIDER", "off")]);
    let t = owner(&app).await;
    accept_from(&app, &t, Some(95)).await;
    let item = to_inbox(
        &app,
        &t,
        "facture-sil.png",
        "image/png",
        &qr_png(&qr_payload("312.65")),
    )
    .await;
    let id = item["id"].as_str().unwrap();
    let worker = homy_api::worker::worker(&state);
    while worker.run_once().await.unwrap() {}

    let r = send(&app, "GET", &format!("/api/inbox/{id}"), Some(&t), None).await;
    assert_eq!(r.json["status"], "filed", "{:?}", r.json);
    assert_eq!(r.json["filed_as"], "invoice");
    assert_eq!(r.json["extraction"]["qr_bill"], true);
    let inv_id = r.json["filed_id"].as_str().unwrap();
    let inv = send(
        &app,
        "GET",
        &format!("/api/invoices/{inv_id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(inv.json["payee"], "Services Industriels de Lausanne");
    assert_eq!(inv.json["amount_minor"], 31265);
    assert_eq!(inv.json["iban"], "CH44 3199 9123 0008 8901 2");
    assert_eq!(inv.json["reference"], "21 00000 00003 13947 14300 09017");
    let doc_id = inv.json["document_id"].as_str().unwrap();
    let doc = send(
        &app,
        "GET",
        &format!("/api/documents/{doc_id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(doc.json["kind"], "invoice");
    assert_eq!(doc.json["notes"], "Electricité 4e trimestre");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn file_review_item_as_invoice(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[("HOMY_AI_PROVIDER", "off")]);
    let t = owner(&app).await;
    let item = to_inbox(
        &app,
        &t,
        "bill.jpg",
        "image/jpeg",
        b"\xff\xd8not a real jpeg",
    )
    .await;
    let id = item["id"].as_str().unwrap();
    homy_api::worker::worker(&state).run_once().await.unwrap();
    let uri = format!("/api/inbox/{id}/file");
    let r = send(
        &app,
        "POST",
        &uri,
        Some(&t),
        Some(json!({"target":"invoice"})),
    )
    .await;
    assert_eq!(r.status, 400, "payee is required");
    assert_eq!(
        send(&app, "GET", "/api/documents", Some(&t), None)
            .await
            .json["total"],
        0
    );

    let r = send(
        &app,
        "POST",
        &uri,
        Some(&t),
        Some(json!({
            "target":"invoice", "title":"Garage – service", "payee":"Garage du Lac",
            "amount_minor": 48900, "due_date":"2027-01-15"
        })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["filed_as"], "invoice");
    let s = send(
        &app,
        "GET",
        "/api/invoices/summary?today=2026-12-22",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(s.json["open_total"]["CHF"], 48900);
    assert_eq!(s.json["next"][0]["payee"], "Garage du Lac");
}
