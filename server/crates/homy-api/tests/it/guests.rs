use crate::common;
use axum::{Router, body::Body, http::Request};
use chrono::{Days, Utc};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

pub(crate) async fn join(
    app: &Router,
    owner: &str,
    email: &str,
    invite: Value,
) -> (String, String) {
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
    (
        r.json["token"].as_str().unwrap().to_string(),
        r.json["user"]["id"].as_str().unwrap().to_string(),
    )
}

pub(crate) async fn upload(app: &Router, token: &str, name: &str, space: &str) -> (u16, Value) {
    let b = "homyboundary";
    let body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\n{space}\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
         Content-Type: text/plain\r\n\r\n{name} body\r\n--{b}--\r\n"
    );
    let req = Request::post("/api/documents")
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

fn titles(r: &TestResponse) -> Vec<String> {
    r.json["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["title"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn guests_get_calendar_and_lists_until_their_last_day(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let tomorrow = Utc::now().date_naive() + Days::new(1);

    // Only the owner invites guests, and only as members.
    let (adult, _) = join(&app, &t, "ana@example.com", json!({"role": "admin"})).await;
    let r = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&adult),
        Some(json!({"role": "member", "profile": "guest"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "admin", "profile": "guest"})),
    )
    .await;
    assert_eq!(r.status, 400);

    let (guest, guest_id) = join(
        &app,
        &t,
        "nana@example.com",
        json!({"role": "member", "profile": "guest", "access_until": tomorrow}),
    )
    .await;
    let me = send(&app, "GET", "/api/me", Some(&guest), None).await;
    assert_eq!(me.status, 200);
    let mine = &me.json["households"][0]["my_apps"];
    assert_eq!(mine, &json!(["calendar", "shopping"]));
    // The household list says guest, so the switcher can show it (the role stays member).
    assert_eq!(me.json["households"][0]["profile"], "guest");
    assert_eq!(me.json["households"][0]["role"], "member");
    let policy = format!("/api/households/current/members/{guest_id}/policy");
    let p = send(&app, "GET", &policy, Some(&t), None).await;
    assert_eq!(p.json["profile"], "guest");
    assert_eq!(p.json["access_until"], json!(tomorrow));
    assert_eq!(p.json["ai_enabled"], false);

    for (uri, status) in [
        ("/api/events?from=2026-01-01&to=2026-02-01", 200),
        ("/api/shopping/lists", 200),
        ("/api/invoices", 404),
        ("/api/documents", 404),
        ("/api/inbox", 403),
    ] {
        let r = send(&app, "GET", uri, Some(&guest), None).await;
        assert_eq!(r.status, status, "{uri}: {:?}", r.json);
    }

    // Turning every app back on does not widen a guest.
    let r = send(
        &app,
        "PATCH",
        &policy,
        Some(&t),
        Some(json!({"disabled_apps": []})),
    )
    .await;
    assert_eq!(r.status, 200);
    let r = send(&app, "GET", "/api/activity/badge", Some(&guest), None).await;
    assert_eq!(r.status, 403, "guests don't follow background work");
    let r = send(&app, "GET", "/api/invoices", Some(&guest), None).await;
    assert_eq!(r.status, 404);

    // After their last day, the guest is out.
    let yesterday = Utc::now().date_naive() - Days::new(1);
    send(
        &app,
        "PATCH",
        &policy,
        Some(&t),
        Some(json!({"access_until": yesterday})),
    )
    .await;
    let r = send(&app, "GET", "/api/me", Some(&guest), None).await;
    assert_eq!(r.status, 403);
    assert!(
        r.json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("guest access ended")
    );
    // The owner can extend it.
    send(
        &app,
        "PATCH",
        &policy,
        Some(&t),
        Some(json!({"access_until": null})),
    )
    .await;
    let r = send(&app, "GET", "/api/me", Some(&guest), None).await;
    assert_eq!(r.status, 200);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_childs_family_uploads_wait_for_a_guardian(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let (adult, _) = join(&app, &t, "ana@example.com", json!({"role": "member"})).await;
    let (kid, kid_id) = join(
        &app,
        &t,
        "leo@example.com",
        json!({"role": "member", "profile": "child"}),
    )
    .await;
    let p = send(
        &app,
        "GET",
        &format!("/api/households/current/members/{kid_id}/policy"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(p.json["uploads_need_approval"], true);

    // The child's Family upload stays theirs, waiting.
    let (s, drawing) = upload(&app, &kid, "drawing.txt", "family").await;
    assert_eq!(s, 201, "{drawing:?}");
    assert_eq!(owner_of(&app, &kid, &drawing).await, json!(kid_id));
    assert_eq!(drawing["awaiting_approval"], true);
    let (_, poem) = upload(&app, &kid, "poem.txt", "family").await;
    // Their own space needs nothing.
    let (_, diary) = upload(&app, &kid, "diary.txt", "mine").await;
    assert_eq!(diary["awaiting_approval"], false);

    let r = send(&app, "GET", "/api/documents", Some(&adult), None).await;
    assert!(titles(&r).is_empty());
    // Adults without children to supervise have nothing to approve, and cannot decide.
    let r = send(
        &app,
        "GET",
        "/api/households/current/approvals",
        Some(&adult),
        None,
    )
    .await;
    assert_eq!(r.json, json!([]));
    let uri = format!(
        "/api/households/current/approvals/document/{}",
        drawing["id"].as_str().unwrap()
    );
    let r = send(
        &app,
        "POST",
        &uri,
        Some(&adult),
        Some(json!({"approve": true})),
    )
    .await;
    assert_eq!(r.status, 403);

    let r = send(
        &app,
        "GET",
        "/api/households/current/approvals",
        Some(&t),
        None,
    )
    .await;
    let list = r.json.as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["kind"], "document");
    assert_eq!(list[0]["owner_name"], json!("leo"));

    // Approved: it is the Family's. Declined: it stays the child's.
    let r = send(&app, "POST", &uri, Some(&t), Some(json!({"approve": true}))).await;
    assert_eq!(r.status, 204);
    let r = send(&app, "POST", &uri, Some(&t), Some(json!({"approve": true}))).await;
    assert_eq!(r.status, 404);
    let decline = format!(
        "/api/households/current/approvals/document/{}",
        poem["id"].as_str().unwrap()
    );
    let r = send(
        &app,
        "POST",
        &decline,
        Some(&t),
        Some(json!({"approve": false})),
    )
    .await;
    assert_eq!(r.status, 204);
    let r = send(&app, "GET", "/api/documents", Some(&adult), None).await;
    assert_eq!(titles(&r), ["drawing"]);
    let r = send(
        &app,
        "GET",
        &format!("/api/documents/{}", poem["id"].as_str().unwrap()),
        Some(&kid),
        None,
    )
    .await;
    assert_eq!(r.json["awaiting_approval"], false);
    assert_eq!(owner_of(&app, &kid, &r.json).await, json!(kid_id));

    // Moving their own document to Family asks again.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/documents/{}", diary["id"].as_str().unwrap()),
        Some(&kid),
        Some(json!({"space": "family"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["awaiting_approval"], true);
    assert_eq!(owner_of(&app, &kid, &r.json).await, json!(kid_id));
    let r = send(
        &app,
        "GET",
        "/api/households/current/approvals",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json.as_array().unwrap().len(), 1);
}
