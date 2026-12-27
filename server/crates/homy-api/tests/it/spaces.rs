use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn upload(app: &Router, token: &str, name: &str, bytes: &[u8], space: &str) -> (u16, Value) {
    let b = "homyboundary";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\n{space}\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
         Content-Type: text/plain\r\n\r\n"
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
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// Owner, an adult member and a child; returns their tokens and the child's id.
async fn family(app: &Router) -> (String, String, String, String) {
    let t = owner(app).await;
    let mut out = vec![];
    for email in ["ana@example.com", "leo@example.com"] {
        let inv = send(
            app,
            "POST",
            "/api/households/current/invites",
            Some(&t),
            Some(json!({"role": "member"})),
        )
        .await;
        let r = register(app, email, inv.json["code"].as_str()).await;
        out.push((
            r.json["token"].as_str().unwrap().to_string(),
            r.json["user"]["id"].as_str().unwrap().to_string(),
        ));
    }
    let (child, child_id) = out.pop().unwrap();
    let (adult, _) = out.pop().unwrap();
    let r = send(
        app,
        "PATCH",
        &format!("/api/households/current/members/{child_id}/policy"),
        Some(&t),
        Some(json!({"profile": "child"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    (t, adult, child, child_id)
}

fn titles(r: &Value) -> Vec<String> {
    let items = r.get("items").unwrap_or(r);
    let mut v: Vec<String> = items
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            d["title"]
                .as_str()
                .or(d["name"].as_str())
                .unwrap()
                .to_string()
        })
        .collect();
    v.sort();
    v
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn private_items_are_visible_to_their_owner_and_guardians(db: PgPool) {
    let app = test_app(db);
    let (t, adult, child, _) = family(&app).await;

    // Documents.
    let (s, mine) = upload(&app, &adult, "journal.txt", b"my diary", "mine").await;
    assert_eq!(s, 201, "{mine:?}");
    assert!(owner_of(&app, &adult, &mine).await.is_string());
    let (s, _) = upload(&app, &adult, "wifi.txt", b"family wifi password", "family").await;
    assert_eq!(s, 201);
    let (s, kid_doc) = upload(&app, &child, "drawing.txt", b"a drawing", "mine").await;
    assert_eq!(s, 201);
    let mine_id = mine["id"].as_str().unwrap();
    let kid_id = kid_doc["id"].as_str().unwrap();

    // Another adult (even the owner) never sees an adult's private document.
    let r = send(
        &app,
        "GET",
        &format!("/api/documents/{mine_id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    let r = send(
        &app,
        "GET",
        &format!("/api/documents/{mine_id}/file"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    // The owner supervises the child.
    let r = send(
        &app,
        "GET",
        &format!("/api/documents/{kid_id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200);
    // The child doesn't see the adult's private document either.
    let r = send(
        &app,
        "GET",
        &format!("/api/documents/{mine_id}"),
        Some(&child),
        None,
    )
    .await;
    assert_eq!(r.status, 404);

    // The child's space is in the guardian's lists once they select it.
    let r = send(&app, "GET", "/api/documents", Some(&t), None).await;
    assert_eq!(titles(&r.json), ["wifi"]);
    let spaces = send(&app, "GET", "/api/spaces", Some(&t), None).await;
    let every: Vec<_> = spaces
        .json
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].clone())
        .collect();
    let view = json!({"selected": every});
    let r = send(&app, "PUT", "/api/spaces/view", Some(&t), Some(view)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(&app, "GET", "/api/documents", Some(&t), None).await;
    assert_eq!(titles(&r.json), ["drawing", "wifi"]);
    let r = send(
        &app,
        "GET",
        "/api/documents?space=family",
        Some(&adult),
        None,
    )
    .await;
    assert_eq!(titles(&r.json), ["wifi"]);
    let r = send(&app, "GET", "/api/documents?space=mine", Some(&adult), None).await;
    assert_eq!(titles(&r.json), ["journal"]);

    // Moving to Family shares it.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/documents/{mine_id}"),
        Some(&adult),
        Some(json!({"space": "family"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(
        &app,
        "GET",
        &format!("/api/documents/{mine_id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200);

    // Events.
    let r = send(&app, "POST", "/api/events", Some(&adult), Some(json!({
        "title": "Therapy", "starts_at": "2026-12-28T09:00:00Z", "ends_at": "2026-12-28T10:00:00Z",
        "space": "mine"
    }))).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let private_event = r.json["id"].as_str().unwrap().to_string();
    send(&app, "POST", "/api/events", Some(&t), Some(json!({
        "title": "Dinner", "starts_at": "2026-12-28T18:00:00Z", "ends_at": "2026-12-28T20:00:00Z",
        "space": "family"
    }))).await;
    let range = "/api/events?from=2026-12-28&to=2026-12-28&tz=UTC";
    let r = send(&app, "GET", range, Some(&adult), None).await;
    assert_eq!(titles(&r.json), ["Dinner", "Therapy"]);
    let r = send(&app, "GET", range, Some(&t), None).await;
    assert_eq!(titles(&r.json), ["Dinner"]);
    let r = send(
        &app,
        "GET",
        &format!("{range}&space=mine"),
        Some(&adult),
        None,
    )
    .await;
    assert_eq!(titles(&r.json), ["Therapy"]);
    let r = send(
        &app,
        "GET",
        &format!("/api/events/{private_event}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/events/{private_event}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 404);

    // Shopping lists.
    let r = send(
        &app,
        "POST",
        "/api/shopping/lists",
        Some(&child),
        Some(json!({
            "name": "Birthday wishes", "space": "mine"
        })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let wishes = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        "/api/shopping/lists",
        Some(&t),
        Some(json!({"name": "Groceries", "space": "family"})),
    )
    .await;
    assert_eq!(r.status, 201);
    let r = send(&app, "GET", "/api/shopping/lists", Some(&adult), None).await;
    assert_eq!(titles(&r.json), ["Groceries"]);
    let r = send(&app, "GET", "/api/shopping/lists", Some(&t), None).await;
    assert_eq!(titles(&r.json), ["Birthday wishes", "Groceries"]);
    let items = format!("/api/shopping/lists/{wishes}/items");
    let r = send(&app, "GET", &items, Some(&adult), None).await;
    assert_eq!(r.status, 404);
    let r = send(
        &app,
        "POST",
        &items,
        Some(&adult),
        Some(json!({"text": "Lego"})),
    )
    .await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn quotas_refuse_uploads_until_raised(db: PgPool) {
    let app = test_app(db);
    let (t, adult, _, _) = family(&app).await;
    let me = send(&app, "GET", "/api/me", Some(&adult), None).await;
    let adult_id = me.json["user"]["id"].as_str().unwrap().to_string();
    let policy = format!("/api/households/current/members/{adult_id}/policy");
    let r = send(
        &app,
        "PATCH",
        &policy,
        Some(&t),
        Some(json!({"storage_quota_bytes": 100})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);

    let (s, _) = upload(&app, &adult, "a.txt", &[b'a'; 60], "mine").await;
    assert_eq!(s, 201);
    // The same content again isn't counted twice.
    let (s, _) = upload(&app, &adult, "a-copy.txt", &[b'a'; 60], "mine").await;
    assert_eq!(s, 201);
    let (s, err) = upload(&app, &adult, "b.txt", &[b'b'; 60], "mine").await;
    assert_eq!(s, 409, "{err:?}");
    assert!(
        err["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Your storage is full"),
        "{err:?}"
    );
    // Family has its own quota.
    let (s, _) = upload(&app, &adult, "b.txt", &[b'b'; 60], "family").await;
    assert_eq!(s, 201);
    send(
        &app,
        "PUT",
        "/api/households/current/quotas",
        Some(&t),
        Some(json!({"default_quota_bytes": null, "shared_quota_bytes": 100})),
    )
    .await;
    let (s, err) = upload(&app, &adult, "c.txt", &[b'c'; 60], "family").await;
    assert_eq!(s, 409);
    assert!(
        err["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Family space is full")
    );

    let r = send(
        &app,
        "PATCH",
        &policy,
        Some(&t),
        Some(json!({"storage_quota_bytes": 1000})),
    )
    .await;
    assert_eq!(r.status, 200);
    let (s, _) = upload(&app, &adult, "b2.txt", &[b'd'; 60], "mine").await;
    assert_eq!(s, 201);

    let u = send(&app, "GET", "/api/me/usage", Some(&adult), None).await;
    assert_eq!(u.json["storage_used_bytes"], 120);
    assert_eq!(u.json["family_used_bytes"], 60);
    assert_eq!(u.json["family_quota_bytes"], 100);

    // Owner overview: sizes per space, owner only.
    let r = send(
        &app,
        "GET",
        "/api/households/current/storage",
        Some(&adult),
        None,
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "GET",
        "/api/households/current/storage",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200);
    let spaces = r.json.as_array().unwrap();
    assert_eq!(spaces.len(), 4);
    assert!(spaces[0]["user_id"].is_null());
    assert_eq!(spaces[0]["used_bytes"], 60);
    let ana = spaces
        .iter()
        .find(|s| s["user_id"] == adult_id.as_str())
        .unwrap();
    assert_eq!(ana["used_bytes"], 120);
    assert_eq!(ana["quota_bytes"], 1000);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn calendar_feed_is_per_member(db: PgPool) {
    let app = test_app(db);
    let (t, adult, _, _) = family(&app).await;
    for (tok, title, space) in [
        (&adult, "Dentist", "mine"),
        (&t, "Gym", "mine"),
        (&t, "Dinner", "family"),
    ] {
        let r = send(&app, "POST", "/api/events", Some(tok), Some(json!({
            "title": title, "starts_at": "2026-12-28T09:00:00Z", "ends_at": "2026-12-28T10:00:00Z",
            "space": space
        }))).await;
        assert_eq!(r.status, 201, "{:?}", r.json);
    }
    let feed = |tok: String| {
        let app = app.clone();
        async move {
            let r = send(&app, "POST", "/api/calendar/feed", Some(&tok), None).await;
            let token = r.json["token"].as_str().unwrap().to_string();
            let req = Request::get(format!("/api/calendar/feed.ics?token={token}"))
                .body(Body::empty())
                .unwrap();
            let (status, _, body) = send_raw(&app, req).await;
            assert_eq!(status, 200);
            String::from_utf8(body).unwrap()
        }
    };
    let mine = feed(adult.clone()).await;
    assert!(mine.contains("Dentist") && mine.contains("Dinner") && !mine.contains("Gym"));
    let owners = feed(t.clone()).await;
    assert!(owners.contains("Gym") && owners.contains("Dinner") && !owners.contains("Dentist"));
    // Each member has their own feed: the owner's is still active after the adult's.
    let r = send(&app, "GET", "/api/calendar/feed", Some(&t), None).await;
    assert_eq!(r.json["active"], true);
}
