use crate::common;
use crate::guests::join;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

const APP: &str = "/api/external-apps/homy.meters";
const READINGS: &str = "/api/ext/v1/records/readings";

async fn call(app: &Router, method: &str, uri: &str, t: &str, body: Value) -> TestResponse {
    let body = (!body.is_null()).then_some(body);
    send(app, method, uri, Some(t), body).await
}

async fn ok(app: &Router, method: &str, uri: &str, t: &str, body: Value) -> Value {
    let r = call(app, method, uri, t, body).await;
    assert!(r.status < 300, "{method} {uri}: {} {:?}", r.status, r.json);
    r.json
}

async fn install(app: &Router, owner: &str) {
    let all = json!({"permissions": ["todo:read", "todo:write"]});
    ok(app, "PUT", APP, owner, all).await;
}

/// Open the app: its token and the address of its frame.
async fn open(app: &Router, t: &str) -> (String, String) {
    let r = ok(app, "POST", &format!("{APP}/open"), t, Value::Null).await;
    let text = |k: &str| r[k].as_str().unwrap().to_string();
    (text("token"), text("frame"))
}

fn reading(value: f64) -> Value {
    json!({"meter": "Water", "value": value, "read_on": "2026-12-30"})
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn only_the_owner_installs_and_children_wait(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let (admin, _) = join(&app, &t, "ana@example.com", json!({"role": "admin"})).await;
    let (kid, kid_id) = join(&app, &t, "leo@example.com", json!({"role": "member"})).await;
    let guest = json!({"role": "member", "profile": "guest"});
    let (guest, guest_id) = join(&app, &t, "gus@example.com", guest).await;
    let policy = format!("/api/households/current/members/{kid_id}/policy");
    ok(&app, "PATCH", &policy, &t, json!({"profile": "child"})).await;

    let all = json!({"permissions": ["todo:read", "todo:write"]});
    assert_eq!(
        call(&app, "PUT", APP, &admin, all.clone()).await.status,
        403
    );
    let other = "/api/external-apps/someone.else";
    assert_eq!(call(&app, "PUT", other, &t, all).await.status, 404);
    // The owner accepts exactly what the app asks for.
    let less = json!({"permissions": ["todo:read"]});
    assert_eq!(call(&app, "PUT", APP, &t, less).await.status, 409);
    let list = ok(&app, "GET", "/api/external-apps", &admin, Value::Null).await;
    assert_eq!(list, json!([]));
    install(&app, &t).await;

    let opens = format!("{APP}/open");
    for (who, status) in [(&t, 200), (&admin, 200), (&kid, 404), (&guest, 404)] {
        assert_eq!(
            call(&app, "POST", &opens, who, Value::Null).await.status,
            status
        );
    }
    let member = |id: &str| format!("{APP}/members/{id}");
    let on = json!({"enabled": true});
    assert_eq!(
        call(&app, "PUT", &member(&kid_id), &admin, on.clone())
            .await
            .status,
        403
    );
    assert_eq!(
        call(&app, "PUT", &member(&guest_id), &t, on.clone())
            .await
            .status,
        400
    );
    ok(&app, "PUT", &member(&kid_id), &t, on).await;
    open(&app, &kid).await;

    // Another household on the same server doesn't have it.
    let list = ok(&app, "GET", "/api/apps/catalog", &t, Value::Null).await;
    assert_eq!(list.as_array().unwrap().len(), 8, "built-in apps only");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_apps_token_opens_nothing_else(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    install(&app, &t).await;
    let (token, frame) = open(&app, &t).await;

    ok(&app, "GET", "/api/ext/v1/me", &token, Value::Null).await;
    for uri in [
        "/api/me",
        "/api/documents",
        "/api/external-apps",
        "/api/todo/lists",
    ] {
        assert_eq!(
            call(&app, "GET", uri, &token, Value::Null).await.status,
            401,
            "{uri}"
        );
    }
    // A session doesn't open the API of apps, nor does the frame's ticket.
    let ticket = frame.split('/').nth(2).unwrap().to_string();
    for wrong in [&t, &ticket] {
        assert_eq!(
            call(&app, "GET", READINGS, wrong, Value::Null).await.status,
            401
        );
    }
    ok(&app, "PATCH", APP, &t, json!({"enabled": false})).await;
    assert_eq!(
        call(&app, "GET", READINGS, &token, Value::Null)
            .await
            .status,
        401
    );
    assert_eq!(file(&app, &frame).await.0, 404);
    ok(&app, "PATCH", APP, &t, json!({"enabled": true})).await;
    ok(&app, "GET", READINGS, &token, Value::Null).await;
    ok(&app, "POST", "/api/auth/logout", &t, Value::Null).await;
    assert_eq!(
        call(&app, "GET", READINGS, &token, Value::Null)
            .await
            .status,
        401
    );
    assert_eq!(file(&app, &frame).await.0, 404);
}

/// A file of the frame: its status, policy and text.
async fn file(app: &Router, uri: &str) -> (u16, String, String) {
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let req = Request::get(uri)
        .header("host", "home.test:8787")
        .body(Body::empty())
        .unwrap();
    let r = app.clone().oneshot(req).await.unwrap();
    let policy = r.headers().get("content-security-policy");
    let policy = policy
        .map(|v| v.to_str().unwrap().to_string())
        .unwrap_or_default();
    let status = r.status().as_u16();
    let body = r.into_body().collect().await.unwrap().to_bytes();
    (status, policy, String::from_utf8_lossy(&body).into())
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_frame_is_sealed(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    install(&app, &t).await;
    let (_, frame) = open(&app, &t).await;
    let folder = frame.strip_suffix("index.html").unwrap();

    let (status, policy, _) = file(&app, &frame).await;
    assert_eq!(status, 200);
    assert!(
        policy.starts_with("sandbox allow-scripts; default-src 'none';"),
        "{policy}"
    );
    assert!(
        policy.contains(&format!("script-src home.test:8787{folder};")),
        "{policy}"
    );
    assert!(policy.contains("connect-src 'none'") && !policy.contains("same-origin"));
    let (_, _, script) = file(&app, &format!("{folder}app.js")).await;
    assert!(
        script.lines().next().unwrap().contains("RTCPeerConnection"),
        "{script}"
    );
    for gone in ["homy-app.json", "../app.js", "nope.js"] {
        assert_eq!(
            file(&app, &format!("{folder}{gone}")).await.0,
            404,
            "{gone}"
        );
    }
    assert_eq!(file(&app, "/ext-frame/hof_wrong/index.html").await.0, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn records_follow_spaces_and_fields(db: PgPool) {
    let app = test_app(db.clone());
    let t = owner(&app).await;
    let (ana, _) = join(&app, &t, "ana@example.com", json!({"role": "admin"})).await;
    install(&app, &t).await;
    let (mine, _) = open(&app, &t).await;
    let (hers, _) = open(&app, &ana).await;

    let private = ok(&app, "POST", READINGS, &mine, json!({"data": reading(9.0)})).await;
    let shared = json!({"data": reading(10.0), "space": "family"});
    let shared = ok(&app, "POST", READINGS, &mine, shared).await;
    let one = |r: &Value| format!("{READINGS}/{}", r["id"].as_str().unwrap());

    // Mine is private, whoever asks and however.
    let list = ok(&app, "GET", READINGS, &hers, Value::Null).await;
    assert_eq!(
        (&list["total"], &list["records"][0]["id"]),
        (&json!(1), &shared["id"])
    );
    let change = json!({"data": reading(1.0), "version": 1});
    for (method, body) in [
        ("GET", Value::Null),
        ("PUT", change.clone()),
        ("DELETE", Value::Null),
    ] {
        assert_eq!(
            call(&app, method, &one(&private), &hers, body).await.status,
            404
        );
    }

    // Numbers sort as numbers.
    let list = ok(
        &app,
        "GET",
        &format!("{READINGS}?sort=value"),
        &mine,
        Value::Null,
    )
    .await;
    let values: Vec<_> = list["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["data"]["value"])
        .collect();
    assert_eq!(values, [&json!(9.0), &json!(10.0)]);
    let none = ok(
        &app,
        "GET",
        &format!("{READINGS}?field=meter&equals=Gas"),
        &mine,
        Value::Null,
    )
    .await;
    assert_eq!(none["total"], 0);
    for bad in ["?sort=nope", "?field=nope&equals=1"] {
        let r = call(&app, "GET", &format!("{READINGS}{bad}"), &mine, Value::Null).await;
        assert_eq!(r.status, 400);
    }

    // The second to save doesn't write over the first.
    ok(&app, "PUT", &one(&shared), &hers, change.clone()).await;
    assert_eq!(
        call(&app, "PUT", &one(&shared), &mine, change).await.status,
        409
    );

    for data in [
        json!({"meter": "Water"}),
        json!({"meter": 1, "value": 1, "read_on": "2026-12-30"}),
    ] {
        assert_eq!(
            call(&app, "POST", READINGS, &mine, json!({"data": data}))
                .await
                .status,
            400
        );
    }
    let long = json!({"meter": "x".repeat(70_000), "value": 1, "read_on": "2026-12-30"});
    assert_eq!(
        call(&app, "POST", READINGS, &mine, json!({"data": long}))
            .await
            .status,
        409
    );
    let elsewhere = "/api/ext/v1/records/other";
    assert_eq!(
        call(&app, "GET", elsewhere, &mine, Value::Null)
            .await
            .status,
        404
    );

    // Removing takes every record with it.
    let usage = ok(&app, "GET", &format!("{APP}/usage"), &t, Value::Null).await;
    assert_eq!(usage["records"], 2);
    assert_eq!(
        call(&app, "DELETE", APP, &ana, Value::Null).await.status,
        403
    );
    ok(&app, "DELETE", APP, &t, Value::Null).await;
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM ext_records")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_reader_of_a_space_cannot_write(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let (ana, ana_id) = join(&app, &t, "ana@example.com", json!({"role": "member"})).await;
    install(&app, &t).await;
    let space = json!({"name": "Parents", "members": [{"user_id": ana_id, "role": "read"}]});
    let space = ok(&app, "POST", "/api/spaces", &t, space).await;
    let (hers, _) = open(&app, &ana).await;
    let r = json!({"data": reading(1.0), "space": space["id"]});
    assert_eq!(call(&app, "POST", READINGS, &hers, r).await.status, 403);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn each_member_answers_for_their_own_data(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let t_id = ok(&app, "GET", "/api/me", &t, Value::Null).await["user"]["id"].clone();
    let (ana, ana_id) = join(&app, &t, "ana@example.com", json!({"role": "admin"})).await;
    let (kid, kid_id) = join(&app, &t, "leo@example.com", json!({"role": "member"})).await;
    let policy = format!("/api/households/current/members/{kid_id}/policy");
    ok(&app, "PATCH", &policy, &t, json!({"profile": "child"})).await;
    install(&app, &t).await;
    ok(
        &app,
        "PUT",
        &format!("{APP}/members/{kid_id}"),
        &t,
        json!({"enabled": true}),
    )
    .await;

    let allowed = |id: &str| format!("{APP}/allowed/{id}");
    let yes = json!({"permissions": ["todo:read"]});
    let (hers, _) = open(&app, &ana).await;
    let me = ok(&app, "GET", "/api/ext/v1/me", &hers, Value::Null).await;
    assert_eq!(me["permissions"], json!([]), "nothing before she answers");
    assert!(me.get("email").is_none());
    // Not the owner for another adult, not a child for themselves, not more than was granted.
    assert_eq!(
        call(&app, "PUT", &allowed(&ana_id), &t, yes.clone())
            .await
            .status,
        403
    );
    assert_eq!(
        call(&app, "PUT", &allowed(&kid_id), &kid, yes.clone())
            .await
            .status,
        403
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            &allowed(t_id.as_str().unwrap()),
            &ana,
            yes.clone()
        )
        .await
        .status,
        403
    );
    let more = json!({"permissions": ["calendar:read"]});
    assert_eq!(
        call(&app, "PUT", &allowed(&ana_id), &ana, more)
            .await
            .status,
        400
    );

    ok(&app, "PUT", &allowed(&ana_id), &ana, yes.clone()).await;
    ok(&app, "PUT", &allowed(&kid_id), &t, yes).await;
    // The owner reads back what they answered for the child; Ana's answer is hers alone.
    let list = ok(&app, "GET", &format!("{APP}/members"), &t, Value::Null).await;
    let answer = |id: &str| {
        let m = list.as_array().unwrap().iter().find(|m| m["user_id"] == id);
        m.unwrap()["child_allows"].clone()
    };
    assert_eq!(answer(&kid_id), json!(true));
    assert_eq!(answer(&ana_id), Value::Null);
    let me = ok(&app, "GET", "/api/ext/v1/me", &hers, Value::Null).await;
    assert_eq!(me["permissions"], json!(["todo:read"]));
    ok(
        &app,
        "PUT",
        &allowed(&ana_id),
        &ana,
        json!({"permissions": []}),
    )
    .await;
    let me = ok(&app, "GET", "/api/ext/v1/me", &hers, Value::Null).await;
    assert_eq!(me["permissions"], json!([]), "taken back at once");
}
