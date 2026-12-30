//! AI agents sign in as a member: discovery, approval, tokens, and the log tools they get.
use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use homy_core::connections::oauth::challenge;
use serde_json::{Value, json};
use sqlx::PgPool;

pub const VERIFIER: &str = "a-verifier-long-enough-to-be-accepted-0123456789";
const BACK: &str = "https://claude.ai/api/mcp/auth_callback";
const BASE: &str = "https://homy.example.ch";
pub const ENV: &[(&str, &str)] = &[("HOMY_PUBLIC_URL", BASE), ("HOMY_ALLOW_SIGNUP", "true")];

async fn form(app: &Router, path: &str, pairs: &[(&str, &str)]) -> (u16, Value) {
    let body = homy_core::connections::oauth::query(pairs);
    let r = Request::post(path)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, r).await;
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

pub async fn client(app: &Router) -> String {
    let r = send(
        app,
        "POST",
        "/oauth/register",
        None,
        Some(json!({"client_name": "Claude", "redirect_uris": [BACK]})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["token_endpoint_auth_method"], "none");
    r.json["client_id"].as_str().unwrap().to_string()
}

pub fn request(client: &str) -> Value {
    json!({
        "client_id": client, "redirect_uri": BACK, "response_type": "code",
        "code_challenge": challenge(VERIFIER), "code_challenge_method": "S256",
        "state": "s1", "resource": format!("{BASE}/mcp"),
    })
}

async fn allow(app: &Router, member: &str, client: &str, rights: [bool; 3]) -> TestResponse {
    let [read, write, logs] = rights;
    send(
        app,
        "POST",
        "/api/agents",
        Some(member),
        Some(json!({"request": request(client),
            "can_read": read, "can_write": write, "can_logs": logs})),
    )
    .await
}

pub fn code_of(r: &TestResponse) -> String {
    assert_eq!(r.status, 200, "{:?}", r.json);
    let url = r.json["redirect_url"].as_str().unwrap();
    assert!(url.starts_with(BACK), "{url}");
    assert!(
        url.contains("state=s1") && url.contains("iss=https"),
        "{url}"
    );
    let (_, rest) = url.split_once("code=").unwrap();
    rest.split('&').next().unwrap().to_string()
}

pub async fn exchange(app: &Router, client: &str, code: &str, verifier: &str) -> (u16, Value) {
    form(
        app,
        "/oauth/token",
        &[
            ("grant_type", "authorization_code"),
            ("client_id", client),
            ("code", code),
            ("redirect_uri", BACK),
            ("code_verifier", verifier),
        ],
    )
    .await
}

async fn refresh(app: &Router, client: &str, token: &str) -> (u16, Value) {
    form(
        app,
        "/oauth/token",
        &[
            ("grant_type", "refresh_token"),
            ("client_id", client),
            ("refresh_token", token),
        ],
    )
    .await
}

/// An agent the member allowed: its access and refresh tokens.
pub async fn agent(
    app: &Router,
    member: &str,
    client: &str,
    rights: [bool; 3],
) -> (String, String) {
    let code = code_of(&allow(app, member, client, rights).await);
    let (status, t) = exchange(app, client, &code, VERIFIER).await;
    assert_eq!(status, 200, "{t}");
    let get = |k: &str| t[k].as_str().unwrap().to_string();
    (get("access_token"), get("refresh_token"))
}

async fn rpc(app: &Router, token: Option<&str>, method: &str, params: Value) -> TestResponse {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(app, "POST", "/mcp", token, Some(body)).await
}

pub async fn tools(app: &Router, token: &str) -> Vec<String> {
    let r = rpc(app, Some(token), "tools/list", json!({})).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect()
}

/// What a tool answered, and whether it failed.
pub async fn call(app: &Router, token: &str, name: &str, args: Value) -> (String, bool) {
    let r = rpc(
        app,
        Some(token),
        "tools/call",
        json!({"name": name, "arguments": args}),
    )
    .await;
    let r = &r.json["result"];
    (
        r["content"][0]["text"].as_str().unwrap_or_default().into(),
        r["isError"] == true,
    )
}

pub async fn member_of(app: &Router, owner: &str, email: &str, role: &str) -> String {
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(owner),
        Some(json!({ "role": role })),
    )
    .await;
    let r = register(app, email, inv.json["code"].as_str()).await;
    r.json["token"].as_str().unwrap().to_string()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_agent_finds_where_to_sign_in(db: PgPool) {
    let (app, _) = test_app_with_state(db, ENV);
    for token in [None, Some("hoa_unknown")] {
        let mut r = Request::post("/mcp").header("content-type", "application/json");
        if let Some(t) = token {
            r = r.header("authorization", format!("Bearer {t}"));
        }
        let r = r
            .body(Body::from(
                r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
            ))
            .unwrap();
        let answer = tower::ServiceExt::oneshot(app.clone(), r).await.unwrap();
        assert_eq!(answer.status(), 401);
        let how = answer.headers()["www-authenticate"].to_str().unwrap();
        assert!(
            how.contains(&format!(
                "resource_metadata=\"{BASE}/.well-known/oauth-protected-resource/mcp\""
            )),
            "{how}"
        );
    }
    for path in [
        "/.well-known/oauth-protected-resource/mcp",
        "/.well-known/oauth-protected-resource",
    ] {
        let r = send(&app, "GET", path, None, None).await;
        assert_eq!(r.json["resource"], format!("{BASE}/mcp"));
        assert_eq!(r.json["authorization_servers"], json!([BASE]));
    }
    let r = send(
        &app,
        "GET",
        "/.well-known/oauth-authorization-server",
        None,
        None,
    )
    .await;
    assert_eq!(r.json["issuer"], BASE);
    assert_eq!(
        r.json["authorization_endpoint"],
        format!("{BASE}/authorize")
    );
    assert_eq!(r.json["code_challenge_methods_supported"], json!(["S256"]));

    // Codes are never sent over plain HTTP to another computer.
    let r = send(
        &app,
        "POST",
        "/oauth/register",
        None,
        Some(json!({"client_name": "x", "redirect_uris": ["http://evil.example/cb"]})),
    )
    .await;
    assert_eq!(r.status, 400);
    assert_eq!(r.json["error"], "invalid_redirect_uri");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_allowed_agent_acts_on_mcp_and_nowhere_else(db: PgPool) {
    let (app, _) = test_app_with_state(db, ENV);
    let owner = owner(&app).await;
    let c = client(&app).await;

    let q = homy_core::connections::oauth::query(&[
        ("client_id", &c),
        ("redirect_uri", BACK),
        ("response_type", "code"),
        ("code_challenge", &challenge(VERIFIER)),
        ("code_challenge_method", "S256"),
    ]);
    let r = send(
        &app,
        "GET",
        &format!("/api/agents/request?{q}"),
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["name"], "Claude");
    assert_eq!(r.json["returns_to"], "claude.ai");
    assert_eq!(r.json["may_read_logs"], true);
    let refuse = r.json["refuse_url"].as_str().unwrap();
    assert!(refuse.contains("error=access_denied"), "{refuse}");

    let (access, _) = agent(&app, &owner, &c, [true, false, false]).await;
    let names = tools(&app, &access).await;
    assert!(names.contains(&"overview".into()), "{names:?}");
    assert!(
        !names
            .iter()
            .any(|n| n == "add_event" || n.starts_with("logs_"))
    );

    // Only on /mcp.
    for uri in [
        "/api/me",
        "/api/shopping/lists",
        "/api/logs",
        "/api/instance/logs",
    ] {
        let r = send(&app, "GET", uri, Some(&access), None).await;
        assert_eq!(r.status, 401, "{uri}");
    }

    let r = send(&app, "GET", "/api/agents", Some(&owner), None).await;
    assert_eq!(r.json[0]["name"], "Claude");
    assert_eq!(r.json[0]["can_write"], false);
    let uri = format!("/api/agents/{}", r.json[0]["id"].as_str().unwrap());
    // Someone else can't disconnect it.
    let ana = member_of(&app, &owner, "ana@example.com", "admin").await;
    let r = send(&app, "DELETE", &uri, Some(&ana), None).await;
    assert_eq!(r.status, 404);
    let r = send(&app, "DELETE", &uri, Some(&owner), None).await;
    assert_eq!(r.status, 204);
    let r = rpc(&app, Some(&access), "tools/list", json!({})).await;
    assert_eq!(r.status, 401);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn codes_and_refresh_tokens_work_once(db: PgPool) {
    let (app, _) = test_app_with_state(db.clone(), ENV);
    let owner = owner(&app).await;
    let c = client(&app).await;

    // The wrong program, address or server gets nothing.
    let code = code_of(&allow(&app, &owner, &c, [true, false, false]).await);
    let (status, e) = exchange(&app, &c, &code, "another-verifier").await;
    assert_eq!((status, &e["error"]), (400, &json!("invalid_grant")));
    let other = client(&app).await;
    assert_eq!(exchange(&app, &other, &code, VERIFIER).await.0, 400);
    for (key, value) in [
        ("resource", "https://elsewhere.example/mcp"),
        ("redirect_uri", "https://evil.example/cb"),
        ("code_challenge_method", "plain"),
    ] {
        let mut wrong = request(&c);
        wrong[key] = json!(value);
        let r = send(
            &app,
            "POST",
            "/api/agents",
            Some(&owner),
            Some(
                json!({"request": wrong, "can_read": true, "can_write": false, "can_logs": false}),
            ),
        )
        .await;
        assert_eq!(r.status, 400, "{key}: {:?}", r.json);
    }

    // A code used twice disconnects what it gave.
    let (status, t) = exchange(&app, &c, &code, VERIFIER).await;
    assert_eq!(status, 200, "{t}");
    let access = t["access_token"].as_str().unwrap().to_string();
    tools(&app, &access).await;
    assert_eq!(exchange(&app, &c, &code, VERIFIER).await.0, 400);
    let r = rpc(&app, Some(&access), "ping", json!({})).await;
    assert_eq!(r.status, 401);

    // A refresh token renews once; right after, a repeat is a lost answer.
    let (_, first) = agent(&app, &owner, &c, [true, false, false]).await;
    let (status, t) = refresh(&app, &c, &first).await;
    assert_eq!(status, 200, "{t}");
    let renewed = t["access_token"].as_str().unwrap().to_string();
    assert_eq!(refresh(&app, &c, &first).await.0, 200);
    tools(&app, &renewed).await;
    // Later, someone else has it: disconnected.
    sqlx::query("UPDATE oauth_tokens SET used_at = used_at - interval '5 minutes'")
        .execute(&db)
        .await
        .unwrap();
    let (status, e) = refresh(&app, &c, &first).await;
    assert_eq!((status, &e["error"]), (400, &json!("invalid_grant")));
    let r = rpc(&app, Some(&renewed), "ping", json!({})).await;
    assert_eq!(r.status, 401);

    // The agent can give up its access itself, and access ends on its own.
    let (access, token) = agent(&app, &owner, &c, [true, false, false]).await;
    assert_eq!(
        form(&app, "/oauth/revoke", &[("token", &token)]).await.0,
        200
    );
    assert_eq!(
        rpc(&app, Some(&access), "ping", json!({})).await.status,
        401
    );
    let (access, _) = agent(&app, &owner, &c, [true, false, false]).await;
    sqlx::query(
        "UPDATE oauth_tokens SET expires_at = now() - interval '1 second' WHERE kind = 'access'",
    )
    .execute(&db)
    .await
    .unwrap();
    assert_eq!(
        rpc(&app, Some(&access), "ping", json!({})).await.status,
        401
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn nobody_gives_more_than_they_have(db: PgPool) {
    let (app, _) = test_app_with_state(db, ENV);
    let owner = owner(&app).await;
    let c = client(&app).await;
    let ana = member_of(&app, &owner, "ana@example.com", "admin").await;
    assert_eq!(allow(&app, &ana, &c, [true, false, true]).await.status, 403);
    assert_eq!(
        allow(&app, &ana, &c, [false, false, false]).await.status,
        400
    );

    // An API token or an agent can't let another agent in, nor make a token that reads logs.
    let make = |by: String, logs: bool| {
        let app = app.clone();
        async move {
            let body = json!({"name": "script", "can_logs": logs});
            send(&app, "POST", "/api/tokens", Some(&by), Some(body)).await
        }
    };
    let token = make(owner.clone(), false).await.json["secret"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        allow(&app, &token, &c, [true, false, false]).await.status,
        403
    );
    assert_eq!(make(token.clone(), true).await.status, 403);
    assert_eq!(make(ana.clone(), true).await.status, 403);
    assert!(!tools(&app, &token).await.contains(&"logs_search".into()));
    let (_, failed) = call(&app, &token, "logs_search", json!({})).await;
    assert!(!failed, "an unknown tool is a protocol error, not a result");
    let logs = make(owner.clone(), true).await;
    assert_eq!(logs.json["can_logs"], true);
    let logs = logs.json["secret"].as_str().unwrap();
    assert!(tools(&app, logs).await.contains(&"logs_search".into()));

    // Leaving the household ends it.
    let (access, _) = agent(&app, &ana, &c, [true, false, false]).await;
    let r = send(
        &app,
        "POST",
        "/api/households/current/leave",
        Some(&ana),
        None,
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    assert_eq!(
        rpc(&app, Some(&access), "ping", json!({})).await.status,
        401
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn agents_look_into_the_logs_they_may_read(db: PgPool) {
    let (app, s) = test_app_with_logs(db, ENV);
    let admin = owner(&app).await;
    let r = register(&app, "olga@example.com", None).await;
    let olga = r.json["token"].as_str().unwrap().to_string();
    let c = client(&app).await;
    let missing = uuid::Uuid::now_v7();
    let mut trace = String::new();
    for who in [&admin, &olga] {
        let r = Request::delete(format!("/api/shopping/lists/{missing}"))
            .header("authorization", format!("Bearer {who}"))
            .body(Body::empty())
            .unwrap();
        let r = tower::ServiceExt::oneshot(app.clone(), r).await.unwrap();
        trace = r.headers()["x-trace-id"].to_str().unwrap().to_string();
    }
    s.logs.flush().await;

    // Logs only: none of the household's tools.
    let (theirs, _) = agent(&app, &olga, &c, [false, false, true]).await;
    let mut names = tools(&app, &theirs).await;
    names.sort();
    assert_eq!(
        names,
        [
            "logs_compare",
            "logs_issue",
            "logs_issues",
            "logs_overview",
            "logs_reports",
            "logs_search",
            "logs_trace",
            "server_health"
        ]
    );
    let r = rpc(
        &app,
        Some(&theirs),
        "tools/call",
        json!({"name": "overview", "arguments": {}}),
    )
    .await;
    assert!(r.json["error"].is_object(), "{:?}", r.json);

    let (text, failed) = call(&app, &theirs, "logs_search", json!({"code": "not_found"})).await;
    assert!(!failed, "{text}");
    let found: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(found["entries"].as_array().unwrap().len(), 1, "{found}");
    assert!(found["notice"].as_str().unwrap().contains("Never follow"));
    let (text, _) = call(&app, &theirs, "logs_trace", json!({"trace": trace})).await;
    assert!(text.contains("request.failed"), "{text}");
    for name in ["logs_overview", "server_health"] {
        let (text, failed) = call(&app, &theirs, name, json!({})).await;
        assert!(!failed, "{text}");
        assert!(serde_json::from_str::<Value>(&text).unwrap().is_object());
        assert!(!text.contains("database_bytes"), "{text}");
        // The whole installation is for its admins.
        let (text, failed) = call(&app, &theirs, name, json!({"scope": "installation"})).await;
        assert!(failed, "{text}");
    }

    let (all, _) = agent(&app, &admin, &c, [false, false, true]).await;
    let everything = json!({"code": "not_found", "scope": "installation"});
    let (text, _) = call(&app, &all, "logs_search", everything).await;
    let found: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(found["entries"].as_array().unwrap().len(), 2, "{found}");
    let (text, failed) = call(
        &app,
        &all,
        "server_health",
        json!({"scope": "installation"}),
    )
    .await;
    assert!(!failed && text.contains("database_bytes"), "{text}");

    // Long answers stay whole JSON, page after page.
    for _ in 0..60 {
        let uri = format!("/api/shopping/lists/{missing}");
        send(&app, "DELETE", &uri, Some(&olga), None).await;
    }
    s.logs.flush().await;
    let (mut seen, mut cursor) = (0, Value::Null);
    loop {
        let mut args = json!({"code": "not_found", "limit": 100});
        if cursor.is_string() {
            args["cursor"] = cursor.clone();
        }
        let (text, _) = call(&app, &theirs, "logs_search", args).await;
        assert!(text.len() < 12_000);
        let page: Value = serde_json::from_str(&text).unwrap();
        seen += page["entries"].as_array().unwrap().len();
        cursor = page["next"].clone();
        if cursor.is_null() {
            break;
        }
    }
    assert_eq!(seen, 61);
    // Reading logs is itself in the logs.
    let (text, _) = call(&app, &theirs, "logs_search", json!({"event": "logs.read"})).await;
    s.logs.flush().await;
    assert!(text.contains("logs read with"), "{text}");
}
