use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

pub(crate) async fn multipart(
    app: &Router,
    token: &str,
    path: &str,
    filename: &str,
    content: &[u8],
) -> (u16, Value) {
    let b = "homyboundary";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(content);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post(path)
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

fn names(v: &Value) -> Vec<&str> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn crud_search_scope_birthdays(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let t = owner(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/contacts",
        Some(&t),
        Some(json!({
            "name": "Dr Anne Favre", "organization": "Cabinet dentaire",
            "emails": ["anne@favre.ch", " ", "ANNE@favre.ch"], "phones": ["+41 21 555 00 00"],
            "birthday": "1990-03-14", "tags": ["santé"], "favorite": true
        })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let anne = r.json["id"].as_str().unwrap().to_string();
    assert_eq!(
        r.json["emails"],
        json!([{"label": "", "value": "anne@favre.ch"}])
    );
    assert_eq!(r.json["kind"], "person");
    let r = send(
        &app,
        "POST",
        "/api/contacts",
        Some(&t),
        Some(json!({
            "name": "Swisscom", "kind": "organization", "phones": ["0800 800 800"]
        })),
    )
    .await;
    assert_eq!(r.status, 201);
    let r = send(
        &app,
        "POST",
        "/api/contacts",
        Some(&t),
        Some(json!({"name": "x", "emails": ["nope"]})),
    )
    .await;
    assert_eq!(r.status, 400);
    let r = send(
        &app,
        "POST",
        "/api/contacts",
        Some(&t),
        Some(json!({"name": " "})),
    )
    .await;
    assert_eq!(r.status, 400);

    let r = send(&app, "GET", "/api/contacts", Some(&t), None).await;
    assert_eq!(names(&r.json), ["Dr Anne Favre", "Swisscom"]);
    let r = send(&app, "GET", "/api/contacts?q=favre", Some(&t), None).await;
    assert_eq!(names(&r.json), ["Dr Anne Favre"]);
    let r = send(&app, "GET", "/api/contacts?q=0800800", Some(&t), None).await;
    assert_eq!(names(&r.json), ["Swisscom"]);
    let r = send(&app, "GET", "/api/contacts?q=sant%C3%A9", Some(&t), None).await;
    assert_eq!(names(&r.json), ["Dr Anne Favre"]);
    let r = send(&app, "GET", "/api/contacts?favorite=true", Some(&t), None).await;
    assert_eq!(names(&r.json), ["Dr Anne Favre"]);

    // Birthday on the calendar.
    let r = send(
        &app,
        "GET",
        "/api/events?from=2027-03-01&to=2027-03-31&tz=Europe/Zurich",
        Some(&t),
        None,
    )
    .await;
    let b: Vec<_> = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["kind"] == "birthday")
        .collect();
    assert_eq!(b.len(), 1);
    assert_eq!(b[0]["date"], "2027-03-14");
    assert_eq!(b[0]["age"], 37);
    assert_eq!(b[0]["ref_id"].as_str(), Some(anne.as_str()));

    // Update and clear the birthday.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/contacts/{anne}"),
        Some(&t),
        Some(json!({"birthday": null, "favorite": false})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert!(r.json["birthday"].is_null());
    assert_eq!(r.json["organization"], "Cabinet dentaire");

    // Another household sees nothing.
    let other = register(&app, "other@example.com", None).await.json["token"]
        .as_str()
        .unwrap()
        .to_string();
    let r = send(&app, "GET", "/api/contacts?q=favre", Some(&other), None).await;
    assert_eq!(r.json, json!([]));
    let r = send(
        &app,
        "GET",
        &format!("/api/contacts/{anne}"),
        Some(&other),
        None,
    )
    .await;
    assert_eq!(r.status, 404);

    let r = send(
        &app,
        "DELETE",
        &format!("/api/contacts/{anne}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn activity_links_records(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let swisscom = send(
        &app,
        "POST",
        "/api/contacts",
        Some(&t),
        Some(json!({"name": "Swisscom", "kind": "organization"})),
    )
    .await
    .json["id"]
        .as_str()
        .unwrap()
        .to_string();
    for (amount, due) in [
        (8990, "2026-10-31"),
        (8990, "2026-11-30"),
        (9500, "2026-12-31"),
    ] {
        let r = send(
            &app,
            "POST",
            "/api/invoices",
            Some(&t),
            Some(json!({
                "payee": "Swisscom (Schweiz) AG", "amount_minor": amount, "due_date": due
            })),
        )
        .await;
        assert_eq!(r.status, 201);
        if due != "2026-12-31" {
            let id = r.json["id"].as_str().unwrap();
            let r = send(
                &app,
                "POST",
                &format!("/api/invoices/{id}/pay"),
                Some(&t),
                Some(json!({"paid_on": due})),
            )
            .await;
            assert_eq!(r.status, 200, "{:?}", r.json);
        }
    }
    send(
        &app,
        "POST",
        "/api/invoices",
        Some(&t),
        Some(json!({"payee": "Salt", "amount_minor": 100})),
    )
    .await;
    send(&app, "POST", "/api/subscriptions", Some(&t), Some(json!({
        "name": "Swisscom blue TV", "amount_minor": 2500, "interval": "month", "anchor_date": "2026-01-05"
    }))).await;
    send(&app, "POST", "/api/events", Some(&t), Some(json!({
        "title": "Technicien Swisscom", "starts_at": "2027-01-08T08:00:00Z", "tz": "Europe/Zurich"
    }))).await;
    send(
        &app,
        "POST",
        "/api/events",
        Some(&t),
        Some(json!({
            "title": "Swisscom shop (past)", "starts_at": "2026-01-08T08:00:00Z"
        })),
    )
    .await;

    let r = send(
        &app,
        "GET",
        &format!("/api/contacts/{swisscom}/activity?today=2026-12-22"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["invoices"].as_array().unwrap().len(), 3);
    assert_eq!(r.json["invoices"][0]["due_date"], "2026-12-31");
    assert_eq!(r.json["paid_last_year"], json!({"CHF": 17980}));
    assert_eq!(r.json["subscriptions"][0]["name"], "Swisscom blue TV");
    let ev = r.json["events"].as_array().unwrap();
    assert_eq!(ev.len(), 1);
    assert_eq!(ev[0]["title"], "Technicien Swisscom");
}

const VCF: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Favre;Anne;;Dr;\r\nFN:Dr Anne Favre\r\nUID:abc-1\r\n\
EMAIL;TYPE=INTERNET:anne@favre.ch\r\nBDAY:--0614\r\nEND:VCARD\r\n\
BEGIN:VCARD\r\nVERSION:4.0\r\nKIND:org\r\nFN:Mobilière\r\nUID:mobi\r\nTEL:+41 31 389 61 11\r\nEND:VCARD\r\n";

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn vcard_import_export(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let (status, r) = multipart(&app, &t, "/api/contacts/import", "c.vcf", VCF.as_bytes()).await;
    assert_eq!(status, 200, "{r:?}");
    assert_eq!(r, json!({"created": 2, "updated": 0}));
    let (_, r) = multipart(
        &app,
        &t,
        "/api/contacts/import",
        "c.vcf",
        VCF.replace("anne@favre.ch", "anne@cabinet.ch").as_bytes(),
    )
    .await;
    assert_eq!(r, json!({"created": 0, "updated": 2}));
    let r = send(&app, "GET", "/api/contacts", Some(&t), None).await;
    assert_eq!(names(&r.json), ["Dr Anne Favre", "Mobilière"]);
    assert_eq!(
        r.json[0]["emails"],
        json!([{"label": "", "value": "anne@cabinet.ch"}])
    );
    assert_eq!(r.json[0]["birthday"], "1604-06-14");
    assert_eq!(r.json[1]["kind"], "organization");

    // Year-less birthdays have no age.
    let r = send(
        &app,
        "GET",
        "/api/events?from=2027-06-14&to=2027-06-14",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json[0]["kind"], "birthday");
    assert!(r.json[0]["age"].is_null());

    let req = Request::get("/api/contacts/export.vcf")
        .header("authorization", format!("Bearer {t}"))
        .body(Body::empty())
        .unwrap();
    let (status, ct, body) = send_raw(&app, req).await;
    assert_eq!(status, 200);
    assert!(ct.starts_with("text/vcard"));
    let body = String::from_utf8(body).unwrap();
    assert!(body.contains("FN:Dr Anne Favre"));
    assert!(body.contains("FN:Mobilière"));
    assert!(body.contains("BDAY:--0614"));

    let (status, _) = multipart(&app, &t, "/api/contacts/import", "x.vcf", b"hello").await;
    assert_eq!(status, 400);
}
