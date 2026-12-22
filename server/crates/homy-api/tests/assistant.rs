mod common;
use axum::{Router, routing::post};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// A fake Ollama: asks for `add_shopping_items` first, then answers with what the tool returned.
async fn fake_ollama() -> String {
    let app = Router::new().route(
        "/api/chat",
        post(|axum::Json(body): axum::Json<Value>| async move {
            let messages = body["messages"].as_array().cloned().unwrap_or_default();
            let last = messages.last().cloned().unwrap_or(Value::Null);
            assert!(body["tools"].as_array().is_some_and(|t| !t.is_empty()));
            let message = if last["role"] == "tool" {
                json!({"role": "assistant", "content": format!("Done: {}", last["content"].as_str().unwrap_or(""))})
            } else {
                let user = last["content"].as_str().unwrap_or("");
                assert!(user.starts_with('['), "user message carries the date prefix: {user}");
                json!({"role": "assistant", "content": "", "tool_calls": [
                    {"function": {"name": "add_shopping_items", "arguments": {"text": "lait, 6 oeufs"}}}
                ]})
            };
            axum::Json(json!({"message": message, "done_reason": "stop"}))
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn chat_runs_tools_and_keeps_conversations_private(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;

    // Not configured: 409 with a hint.
    let off = send(
        &app,
        "PUT",
        "/api/ai/settings",
        Some(&t),
        Some(json!({"provider": "off"})),
    )
    .await;
    assert_eq!(off.status, 200, "{:?}", off.json);
    let r = send(
        &app,
        "POST",
        "/api/assistant/messages",
        Some(&t),
        Some(json!({"text": "hi"})),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json);

    let url = fake_ollama().await;
    let r = send(
        &app,
        "PUT",
        "/api/ai/settings",
        Some(&t),
        Some(json!({"provider": "ollama", "ollama_url": url, "model": "test"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);

    let r = send(
        &app,
        "POST",
        "/api/assistant/messages",
        Some(&t),
        Some(json!({"text": "Ajoute du lait et 6 oeufs", "tz": "Europe/Zurich"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let msgs = r.json["messages"].as_array().unwrap();
    let roles: Vec<_> = msgs.iter().map(|m| m["role"].as_str().unwrap()).collect();
    assert_eq!(roles, ["user", "assistant", "tool", "assistant"]);
    assert_eq!(msgs[0]["text"], "Ajoute du lait et 6 oeufs");
    assert_eq!(msgs[1]["tool_calls"][0]["name"], "add_shopping_items");
    assert_eq!(msgs[2]["results"][0]["is_error"], false);
    assert!(
        msgs[3]["text"].as_str().unwrap().contains("Lait"),
        "{}",
        msgs[3]["text"]
    );
    let cid = r.json["conversation_id"].as_str().unwrap().to_string();

    let lists = send(&app, "GET", "/api/shopping/lists", Some(&t), None).await;
    assert_eq!(lists.json[0]["open_count"], 2);
    // The tool's chip links to the list it changed.
    let link = &msgs[2]["results"][0]["links"][0];
    assert_eq!(link["kind"], "list");
    assert_eq!(link["id"], lists.json[0]["id"]);

    // Continue the conversation: history is replayed.
    let r = send(
        &app,
        "POST",
        "/api/assistant/messages",
        Some(&t),
        Some(json!({"conversation_id": cid, "text": "encore"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let detail = send(
        &app,
        "GET",
        &format!("/api/assistant/conversations/{cid}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(detail.json["messages"].as_array().unwrap().len(), 8);
    assert_eq!(
        detail.json["conversation"]["title"],
        "Ajoute du lait et 6 oeufs"
    );
    let list = send(&app, "GET", "/api/assistant/conversations", Some(&t), None).await;
    assert_eq!(list.json.as_array().unwrap().len(), 1);

    // Another member of the household cannot see it.
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let kid = register(&app, "kid@example.com", inv.json["code"].as_str()).await;
    let kid = kid.json["token"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "GET",
        &format!("/api/assistant/conversations/{cid}"),
        Some(&kid),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    let r = send(
        &app,
        "GET",
        "/api/assistant/conversations",
        Some(&kid),
        None,
    )
    .await;
    assert_eq!(r.json.as_array().unwrap().len(), 0);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/assistant/conversations/{cid}"),
        Some(&kid),
        None,
    )
    .await;
    assert_eq!(r.status, 404);

    let r = send(
        &app,
        "DELETE",
        &format!("/api/assistant/conversations/{cid}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
}

async fn rpc(app: &Router, token: Option<&str>, body: Value) -> TestResponse {
    send(app, "POST", "/mcp?tz=Europe/Zurich", token, Some(body)).await
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn mcp_lists_and_calls_tools(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let tok = send(
        &app,
        "POST",
        "/api/tokens",
        Some(&t),
        Some(json!({"name": "openclaw"})),
    )
    .await;
    let agent = tok.json["secret"].as_str().unwrap().to_string();

    let r = rpc(
        &app,
        None,
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
    )
    .await;
    assert_eq!(r.status, 401);

    let r = rpc(
        &app,
        Some(&agent),
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
               "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}}),
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(r.json["result"]["serverInfo"]["name"], "homy");

    let r = rpc(
        &app,
        Some(&agent),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    )
    .await;
    assert_eq!(r.status, 202);

    let r = rpc(
        &app,
        Some(&agent),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
    )
    .await;
    let tools = r.json["result"]["tools"].as_array().unwrap();
    assert!(
        tools
            .iter()
            .any(|t| t["name"] == "search_contacts" && t["inputSchema"]["type"] == "object")
    );

    let c = send(
        &app,
        "POST",
        "/api/contacts",
        Some(&t),
        Some(json!({"name": "Dr Martin", "phones": ["+41 21 555 12 34"]})),
    )
    .await;
    assert_eq!(c.status, 201, "{:?}", c.json);

    let r = rpc(
        &app,
        Some(&agent),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
               "params": {"name": "search_contacts", "arguments": {"query": "martin"}}}),
    )
    .await;
    assert_eq!(r.json["result"]["isError"], false, "{:?}", r.json);
    let text = r.json["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("Dr Martin"), "{text}");

    // Bad input comes back as a tool error, not a protocol error.
    let r = rpc(
        &app,
        Some(&agent),
        json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call",
               "params": {"name": "calendar", "arguments": {"from": "2026-01-01", "to": "2026-12-31"}}}),
    )
    .await;
    assert_eq!(r.json["result"]["isError"], true);

    let r = rpc(
        &app,
        Some(&agent),
        json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call",
               "params": {"name": "overview", "arguments": {}}}),
    )
    .await;
    assert_eq!(r.json["result"]["isError"], false, "{:?}", r.json);

    let r = rpc(
        &app,
        Some(&agent),
        json!({"jsonrpc": "2.0", "id": 6, "method": "nope"}),
    )
    .await;
    assert_eq!(r.json["error"]["code"], -32601);
}
