mod common;
use axum::{Router, routing::post};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// A fake Ollama that answers plainly and reports token counts. It echoes whether the system
/// prompt carried the child addendum.
async fn fake_ollama() -> String {
    let app = Router::new().route(
        "/api/chat",
        post(|axum::Json(body): axum::Json<Value>| async move {
            let system = body["messages"][0]["content"].as_str().unwrap_or("");
            let child = system.contains("child of the family");
            axum::Json(json!({
                "message": {"role": "assistant", "content": if child { "Hi kiddo" } else { "Hello" }},
                "done_reason": "stop",
                "prompt_eval_count": 120,
                "eval_count": 8,
            }))
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

/// Owner plus a second member; returns (owner token, member token, member id).
async fn household(app: &Router) -> (String, String, String) {
    let t = owner(app).await;
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let kid = register(app, "kid@example.com", inv.json["code"].as_str()).await;
    let kid_token = kid.json["token"].as_str().unwrap().to_string();
    let kid_id = kid.json["user"]["id"].as_str().unwrap().to_string();
    (t, kid_token, kid_id)
}

fn policy_uri(id: &str) -> String {
    format!("/api/households/current/members/{id}/policy")
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn owner_sets_a_child_profile_and_apps_follow_the_member(db: PgPool) {
    let app = test_app(db);
    let (t, kid, kid_id) = household(&app).await;
    let me = send(&app, "GET", "/api/me", Some(&t), None).await;
    let owner_id = me.json["user"]["id"].as_str().unwrap().to_string();

    // Only the owner edits policies; a member reads their own.
    let r = send(&app, "GET", &policy_uri(&owner_id), Some(&kid), None).await;
    assert_eq!(r.status, 403);
    let r = send(&app, "GET", &policy_uri(&kid_id), Some(&kid), None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["profile"], "adult");
    let r = send(
        &app,
        "PATCH",
        &policy_uri(&kid_id),
        Some(&kid),
        Some(json!({"ai_enabled": true})),
    )
    .await;
    assert_eq!(r.status, 403);
    // Owners are never restricted.
    let r = send(
        &app,
        "PATCH",
        &policy_uri(&owner_id),
        Some(&t),
        Some(json!({"ai_enabled": false})),
    )
    .await;
    assert_eq!(r.status, 400);

    let r = send(
        &app,
        "PATCH",
        &policy_uri(&kid_id),
        Some(&t),
        Some(json!({"profile": "child"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["assistant_can_write"], false);
    assert_eq!(r.json["ai_monthly_messages"], 200);
    assert!(
        r.json["disabled_apps"]
            .as_array()
            .unwrap()
            .contains(&json!("invoices"))
    );

    // Invoices is gone for the child only.
    assert_eq!(
        send(&app, "GET", "/api/invoices", Some(&kid), None)
            .await
            .status,
        404
    );
    assert_eq!(
        send(&app, "GET", "/api/invoices", Some(&t), None)
            .await
            .status,
        200
    );
    let me = send(&app, "GET", "/api/me", Some(&kid), None).await;
    let h = &me.json["households"][0];
    assert!(h["apps"].as_array().unwrap().contains(&json!("invoices")));
    assert!(
        !h["my_apps"]
            .as_array()
            .unwrap()
            .contains(&json!("invoices"))
    );
    assert!(
        h["my_apps"]
            .as_array()
            .unwrap()
            .contains(&json!("calendar"))
    );
    assert_eq!(me.json["policy"]["profile"], "child");
    let me = send(&app, "GET", "/api/me", Some(&t), None).await;
    assert_eq!(me.json["supervised"], json!([kid_id]));
    let members = send(
        &app,
        "GET",
        "/api/households/current/members",
        Some(&t),
        None,
    )
    .await;
    assert!(
        members
            .json
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["profile"] == "child")
    );

    // The child's agent sees no write tools, and cannot call one.
    let tok = send(
        &app,
        "POST",
        "/api/tokens",
        Some(&kid),
        Some(json!({"name": "a"})),
    )
    .await;
    let agent = tok.json["secret"].as_str().unwrap().to_string();
    let list = send(
        &app,
        "POST",
        "/mcp",
        Some(&agent),
        Some(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})),
    )
    .await;
    let names: Vec<&str> = list.json["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"calendar"), "{names:?}");
    assert!(!names.contains(&"add_event"), "{names:?}");
    assert!(!names.contains(&"list_bills"), "{names:?}");
    let call = send(
        &app,
        "POST",
        "/mcp",
        Some(&agent),
        Some(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": "add_event", "arguments": {"title": "x", "date": "2026-12-24"}}})),
    )
    .await;
    assert!(
        call.json["error"].is_object() || call.json["result"]["isError"] == true,
        "{:?}",
        call.json
    );

    // Back to adult: defaults again.
    let r = send(
        &app,
        "PATCH",
        &policy_uri(&kid_id),
        Some(&t),
        Some(json!({"profile": "adult"})),
    )
    .await;
    assert_eq!(r.json["assistant_can_write"], true);
    assert_eq!(
        send(&app, "GET", "/api/invoices", Some(&kid), None)
            .await
            .status,
        200
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn ai_limits_and_usage(db: PgPool) {
    let app = test_app(db);
    let (t, kid, kid_id) = household(&app).await;
    let url = fake_ollama().await;
    let r = send(
        &app,
        "PUT",
        "/api/ai/settings",
        Some(&t),
        Some(json!({"provider": "ollama", "ollama_url": url, "model": "test"})),
    )
    .await;
    assert_eq!(r.status, 200);
    send(
        &app,
        "PATCH",
        &policy_uri(&kid_id),
        Some(&t),
        Some(json!({"profile": "child", "ai_monthly_messages": 1})),
    )
    .await;

    let hi = json!({"text": "hi", "tz": "Europe/Zurich"});
    let r = send(
        &app,
        "POST",
        "/api/assistant/messages",
        Some(&kid),
        Some(hi.clone()),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let last = r.json["messages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(last["text"], "Hi kiddo");
    let r = send(
        &app,
        "POST",
        "/api/assistant/messages",
        Some(&kid),
        Some(hi.clone()),
    )
    .await;
    assert_eq!(r.status, 409);
    assert!(
        r.json["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("assistant messages"),
        "{:?}",
        r.json
    );
    // The owner is not limited.
    let r = send(
        &app,
        "POST",
        "/api/assistant/messages",
        Some(&t),
        Some(hi.clone()),
    )
    .await;
    assert_eq!(r.status, 200);

    let u = send(&app, "GET", "/api/me/usage", Some(&kid), None).await;
    assert_eq!(u.json["messages_used"], 1);
    assert_eq!(u.json["messages_limit"], 1);
    assert_eq!(u.json["input_tokens"], 120);
    assert_eq!(u.json["storage_quota_bytes"], 2_i64 * 1024 * 1024 * 1024);
    let uri = format!("/api/households/current/members/{kid_id}/usage");
    assert_eq!(
        send(&app, "GET", &uri, Some(&t), None).await.json["messages_used"],
        1
    );

    // Turning AI off blocks too; null removes the limit.
    send(
        &app,
        "PATCH",
        &policy_uri(&kid_id),
        Some(&t),
        Some(json!({"ai_monthly_messages": null, "ai_enabled": false})),
    )
    .await;
    let r = send(
        &app,
        "POST",
        "/api/assistant/messages",
        Some(&kid),
        Some(hi.clone()),
    )
    .await;
    assert_eq!(r.status, 409);
    assert!(
        r.json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("turned off")
    );
    send(
        &app,
        "PATCH",
        &policy_uri(&kid_id),
        Some(&t),
        Some(json!({"ai_enabled": true})),
    )
    .await;
    let r = send(
        &app,
        "POST",
        "/api/assistant/messages",
        Some(&kid),
        Some(hi),
    )
    .await;
    assert_eq!(r.status, 200);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn channels_preferences_and_quotas(db: PgPool) {
    let app = test_app(db);
    let (t, kid, kid_id) = household(&app).await;

    send(
        &app,
        "PATCH",
        &policy_uri(&kid_id),
        Some(&t),
        Some(json!({"channels_allowed": false})),
    )
    .await;
    let r = send(
        &app,
        "POST",
        "/api/channels/link-codes",
        Some(&kid),
        Some(json!({"channel": "telegram"})),
    )
    .await;
    assert_eq!(r.status, 403, "{:?}", r.json);

    let r = send(
        &app,
        "PATCH",
        "/api/me/preferences",
        Some(&kid),
        Some(json!({"language": "fr", "time_zone": "Europe/Zurich"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(
        &app,
        "PATCH",
        "/api/me/preferences",
        Some(&kid),
        Some(json!({"theme": "dark", "time_zone": ""})),
    )
    .await;
    assert_eq!(r.json, json!({"language": "fr", "theme": "dark"}));
    let me = send(&app, "GET", "/api/me", Some(&kid), None).await;
    assert_eq!(me.json["preferences"]["language"], "fr");
    let r = send(
        &app,
        "PATCH",
        "/api/me/preferences",
        Some(&kid),
        Some(json!({"theme": "neon"})),
    )
    .await;
    assert_eq!(r.status, 400);

    let q = json!({"default_quota_bytes": 5_000_000_000_i64, "shared_quota_bytes": null});
    assert_eq!(
        send(
            &app,
            "PUT",
            "/api/households/current/quotas",
            Some(&kid),
            Some(q.clone())
        )
        .await
        .status,
        403
    );
    let r = send(
        &app,
        "PUT",
        "/api/households/current/quotas",
        Some(&t),
        Some(q),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let u = send(&app, "GET", "/api/me/usage", Some(&kid), None).await;
    assert_eq!(u.json["storage_quota_bytes"], 5_000_000_000_i64);
    assert_eq!(u.json["storage_used_bytes"], 0);
}
