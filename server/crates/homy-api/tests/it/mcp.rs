//! `/mcp`: both eras of the protocol, and the rest of the platform through the operation tools.
use crate::common;
use crate::oauth::{
    ENV, VERIFIER, agent, call, client, code_of, exchange, member_of, request, tools,
};
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

const VERSION: &str = "io.modelcontextprotocol/protocolVersion";

/// A request of the era without `initialize`, with these headers instead of the right ones.
async fn modern(app: &Router, token: &str, body: Value, change: &[(&str, &str)]) -> (u16, Value) {
    let mut headers = vec![
        ("mcp-protocol-version", "2026-07-28"),
        ("mcp-method", body["method"].as_str().unwrap()),
        ("mcp-name", body["params"]["name"].as_str().unwrap_or("-")),
    ];
    for (k, v) in change {
        headers.retain(|(name, _)| name != k);
        if !v.is_empty() {
            headers.push((k, v));
        }
    }
    let mut r = Request::post("/mcp")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"));
    for (k, v) in headers {
        r = r.header(k, v);
    }
    let (status, _, bytes) = send_raw(app, r.body(Body::from(body.to_string())).unwrap()).await;
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn ask(method: &str, mut params: Value) -> Value {
    params["_meta"] = json!({VERSION: "2026-07-28",
        "io.modelcontextprotocol/clientInfo": {"name": "t", "version": "1"},
        "io.modelcontextprotocol/clientCapabilities": {}});
    json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params})
}

/// An agent the member allowed everything to but the logs.
async fn full_agent(app: &Router, member: &str) -> String {
    let c = client(app).await;
    let r = send(
        app,
        "POST",
        "/api/agents",
        Some(member),
        Some(
            json!({"request": request(&c), "can_read": true, "can_write": true,
            "can_delete": true, "can_logs": false}),
        ),
    )
    .await;
    let (status, t) = exchange(app, &c, &code_of(&r), VERIFIER).await;
    assert_eq!(status, 200, "{t}");
    t["access_token"].as_str().unwrap().into()
}

async fn ok(app: &Router, token: &str, tool: &str, args: Value) -> Value {
    let (text, failed) = call(app, token, tool, args.clone()).await;
    assert!(!failed, "{tool} {args}: {text}");
    serde_json::from_str(&text).unwrap_or(Value::String(text))
}

async fn refused(app: &Router, token: &str, tool: &str, args: Value) -> String {
    let (text, failed) = call(app, token, tool, args.clone()).await;
    assert!(failed, "{tool} {args}: {text}");
    text
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn requests_stand_alone(db: PgPool) {
    let (app, _) = test_app_with_state(db, ENV);
    let owner = owner(&app).await;
    let token = full_agent(&app, &owner).await;

    let (status, r) = modern(&app, &token, ask("server/discover", json!({})), &[]).await;
    assert_eq!(status, 200, "{r}");
    let r = &r["result"];
    assert_eq!(r["resultType"], "complete");
    assert_eq!(r["supportedVersions"][0], "2026-07-28");
    assert_eq!(r["cacheScope"], "private");
    assert_eq!(
        r["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "homy"
    );
    let about = r["instructions"].as_str().unwrap();
    assert!(
        about.contains("chores") && about.contains("find_operations"),
        "{about}"
    );

    let (_, r) = modern(&app, &token, ask("tools/list", json!({})), &[]).await;
    assert!(r["result"]["ttlMs"].is_number(), "{r}");
    let list = r["result"]["tools"].as_array().unwrap();
    let hints = |name: &str| {
        let t = list.iter().find(|t| t["name"] == name).unwrap();
        t["annotations"].clone()
    };
    assert_eq!(hints("overview")["readOnlyHint"], true);
    assert_eq!(hints("add_event")["readOnlyHint"], false);
    assert_eq!(hints("add_event")["destructiveHint"], false);
    assert_eq!(hints("delete_event")["destructiveHint"], true);
    assert_eq!(hints("operation_delete")["destructiveHint"], true);

    let overview = || ask("tools/call", json!({"name": "overview", "arguments": {}}));
    let (status, r) = modern(&app, &token, overview(), &[]).await;
    assert_eq!((status, &r["result"]["isError"]), (200, &json!(false)));
    let (status, _) = modern(
        &app,
        &token,
        overview(),
        &[("mcp-name", "=?base64?b3ZlcnZpZXc=?=")],
    )
    .await;
    assert_eq!(status, 200);

    // Headers and body must say the same.
    for change in [
        ("mcp-name", "add_event"),
        ("mcp-name", ""),
        ("mcp-method", "tools/list"),
        ("mcp-method", ""),
        ("mcp-protocol-version", "2025-11-25"),
        ("mcp-protocol-version", ""),
    ] {
        let (status, r) = modern(&app, &token, overview(), &[change]).await;
        assert_eq!(
            (status, &r["error"]["code"]),
            (400, &json!(-32020)),
            "{change:?} {r}"
        );
    }
    let mut old = overview();
    old["params"]["_meta"][VERSION] = "1900-01-01".into();
    let (status, r) = modern(&app, &token, old, &[("mcp-protocol-version", "1900-01-01")]).await;
    assert_eq!((status, &r["error"]["code"]), (400, &json!(-32022)));
    assert_eq!(r["error"]["data"]["supported"][0], "2026-07-28");
    let mut bare = overview();
    bare["params"]["_meta"] = json!({VERSION: "2026-07-28"});
    let (status, r) = modern(&app, &token, bare, &[]).await;
    assert_eq!((status, &r["error"]["code"]), (400, &json!(-32602)));
    // Gone since this version.
    let (status, r) = modern(&app, &token, ask("ping", json!({})), &[]).await;
    assert_eq!((status, &r["error"]["code"]), (404, &json!(-32601)));

    // A web page elsewhere can't use it.
    let origin = |o| [("origin", o)];
    let (status, _) = modern(&app, &token, overview(), &origin("https://evil.example")).await;
    assert_eq!(status, 403);
    let (status, _) = modern(&app, &token, overview(), &origin("https://homy.example.ch")).await;
    assert_eq!(status, 200);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn older_agents_still_connect(db: PgPool) {
    let (app, _) = test_app_with_state(db, ENV);
    let owner = owner(&app).await;
    let token = full_agent(&app, &owner).await;
    for (asked, given) in [
        ("2025-11-25", "2025-11-25"),
        ("2025-03-26", "2025-03-26"),
        ("2026-07-28", "2025-11-25"),
        ("1900-01-01", "2025-11-25"),
    ] {
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {"protocolVersion": asked}});
        let r = send(&app, "POST", "/mcp", Some(&token), Some(body)).await;
        assert_eq!(r.json["result"]["protocolVersion"], given, "{asked}");
        assert!(r.json["result"].get("resultType").is_none());
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_agent_reaches_what_has_no_tool(db: PgPool) {
    let (app, _) = test_app_with_state(db, ENV);
    let owner = owner(&app).await;
    let token = full_agent(&app, &owner).await;

    // Find it, read how, run it.
    let found = ok(
        &app,
        &token,
        "find_operations",
        json!({"query": "create album"}),
    )
    .await;
    let first = &found["operations"][0];
    assert_eq!(first["operation"], "create_album", "{found}");
    assert_eq!(first["tool"], "operation_change");
    let how = ok(
        &app,
        &token,
        "find_operations",
        json!({"operation": "create_album"}),
    )
    .await;
    assert!(how["body"]["properties"]["name"].is_object(), "{how}");
    let album = ok(
        &app,
        &token,
        "operation_change",
        json!({"operation": "create_album", "body": {"name": "Lisbon"}}),
    )
    .await;
    let id = album["id"].as_str().unwrap();
    let albums = send(&app, "GET", "/api/albums", Some(&owner), None).await;
    assert!(albums.json.to_string().contains("Lisbon"));

    // Each kind has its tool, so that a program can ask before the last two.
    let e = refused(
        &app,
        &token,
        "operation_read",
        json!({"operation": "delete_album", "params": {"id": id}}),
    )
    .await;
    assert!(e.contains("operation_delete"), "{e}");
    ok(
        &app,
        &token,
        "operation_delete",
        json!({"operation": "delete_album", "params": {"id": id}}),
    )
    .await;
    let albums = send(&app, "GET", "/api/albums", Some(&owner), None).await;
    assert!(!albums.json.to_string().contains("Lisbon"));

    // A file, then its text.
    ok(
        &app,
        &token,
        "operation_change",
        json!({"operation": "upload_document", "body": {"title": "Notice"},
            "file": {"name": "notice.txt", "text": "Water is off on Monday."}}),
    )
    .await;
    let docs = ok(
        &app,
        &token,
        "operation_read",
        json!({"operation": "list_documents"}),
    )
    .await;
    assert!(docs.to_string().contains("Notice"), "{docs}");

    // Mistakes say what to do.
    let e = refused(
        &app,
        &token,
        "operation_read",
        json!({"operation": "list_goals", "params": {"nope": 1}}),
    )
    .await;
    assert!(e.contains("nope") && e.contains("today"), "{e}");
    let e = refused(
        &app,
        &token,
        "operation_read",
        json!({"operation": "get_todo_list"}),
    )
    .await;
    assert!(e.contains("needs id"), "{e}");
    let e = refused(
        &app,
        &token,
        "operation_read",
        json!({"operation": "get_todo_list", "params": {"id": ".."}}),
    )
    .await;
    assert!(e.contains("needs id"), "{e}");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn operations_keep_to_what_was_allowed(db: PgPool) {
    let (app, _) = test_app_with_state(db, ENV);
    let owner = owner(&app).await;
    let c = client(&app).await;

    let (reader, _) = agent(&app, &owner, &c, [true, false, false]).await;
    let names = tools(&app, &reader).await;
    assert!(names.contains(&"operation_read".into()));
    assert!(
        !names
            .iter()
            .any(|n| n == "operation_change" || n == "operation_delete")
    );
    let found = ok(&app, &reader, "find_operations", json!({"query": "album"})).await;
    assert!(
        found["operations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|o| o["tool"] == "operation_read"),
        "{found}"
    );

    // Adding and changing never was deleting.
    let (writer, _) = agent(&app, &owner, &c, [true, true, false]).await;
    let names = tools(&app, &writer).await;
    assert!(names.contains(&"add_event".into()) && names.contains(&"operation_change".into()));
    assert!(
        !names
            .iter()
            .any(|n| n == "delete_event" || n == "operation_delete")
    );
    refused(
        &app,
        &writer,
        "operation_change",
        json!({"operation": "files_empty_trash"}),
    )
    .await;
    let r = send(&app, "GET", "/api/agents", Some(&owner), None).await;
    assert!(
        r.json
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a["can_delete"] == false)
    );

    // Links, passwords, members, other people's settings: the member's own.
    let all = full_agent(&app, &owner).await;
    for id in [
        "files_share",
        "create_todo_share",
        "files_create_app_password",
        "create_token",
        "create_invite",
        "send_outbox_mail",
        "list_events",
        "list_contacts",
        "delete_current",
    ] {
        for tool in ["operation_read", "operation_change", "operation_delete"] {
            let e = refused(&app, &all, tool, json!({"operation": id})).await;
            assert!(e.contains("no operation"), "{id}: {e}");
        }
    }

    // An app that is off is gone.
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&owner),
        Some(json!({"enabled": ["documents", "photos"]})),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    let e = refused(
        &app,
        &all,
        "operation_read",
        json!({"operation": "chore_board"}),
    )
    .await;
    assert!(e.contains("no operation"), "{e}");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_agent_sees_what_its_member_sees(db: PgPool) {
    let (app, _) = test_app_with_state(db, ENV);
    let owner = owner(&app).await;
    let ana = member_of(&app, &owner, "ana@example.com", "member").await;
    let mine = full_agent(&app, &owner).await;
    let hers = full_agent(&app, &ana).await;
    let album = ok(
        &app,
        &mine,
        "operation_change",
        json!({"operation": "create_album", "body": {"name": "Surprise"}}),
    )
    .await;
    let seen = ok(
        &app,
        &hers,
        "operation_read",
        json!({"operation": "list_albums"}),
    )
    .await;
    assert!(!seen.to_string().contains("Surprise"), "{seen}");
    let id = album["id"].clone();
    refused(
        &app,
        &hers,
        "operation_delete",
        json!({"operation": "delete_album", "params": {"id": id}}),
    )
    .await;
}

/// Every route that reads without asking for anything answers an agent: one that needs the member
/// signed in, or fails, shows here as soon as it is added.
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn every_plain_read_answers(db: PgPool) {
    let (app, _) = test_app_with_state(db, ENV);
    let owner = owner(&app).await;
    let token = full_agent(&app, &owner).await;
    let areas = ok(&app, &token, "find_operations", json!({})).await["areas"].clone();
    let mut run = 0;
    let mut failed = vec![];
    for area in areas.as_array().unwrap() {
        let found = ok(&app, &token, "find_operations", json!({"area": area})).await;
        assert!(found["more"].is_null(), "{area} is listed whole");
        for o in found["operations"].as_array().unwrap() {
            if o["tool"] != "operation_read" || o["needs"] != json!([]) {
                continue;
            }
            run += 1;
            let (text, bad) = call(
                &app,
                &token,
                "operation_read",
                json!({"operation": o["operation"]}),
            )
            .await;
            if bad {
                failed.push(format!("{}: {text}", o["operation"]));
            }
        }
    }
    assert!(run > 40, "{run}");
    assert!(failed.is_empty(), "{failed:#?}");
}
