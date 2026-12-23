//! The assistant's mail tools: within each account's access, live over IMAP, and nothing is
//! sent without the member.

use crate::common;
use axum::Router;
use common::{fake_imap::*, *};
use homy_core::channels::{self, Content, Inbound};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn member(app: &Router, owner: &str, email: &str) -> String {
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(owner),
        Some(json!({"role": "member"})),
    )
    .await;
    assert_eq!(inv.status, 201, "{:?}", inv.json);
    let r = register(app, email, inv.json["code"].as_str()).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["token"].as_str().unwrap().to_string()
}

async fn agent_token(app: &Router, t: &str) -> String {
    let tok = send(
        app,
        "POST",
        "/api/tokens",
        Some(t),
        Some(json!({"name": "agent"})),
    )
    .await;
    assert_eq!(tok.status, 201, "{:?}", tok.json);
    tok.json["secret"].as_str().unwrap().to_string()
}

async fn tool_names(app: &Router, agent: &str) -> Vec<String> {
    let r = send(
        app,
        "POST",
        "/mcp",
        Some(agent),
        Some(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .filter(|n| n.starts_with("mail_"))
        .collect()
}

/// Call a tool over MCP: (is_error, the result as JSON or the error text).
async fn call(app: &Router, agent: &str, name: &str, args: Value) -> (bool, Value) {
    let r = send(
        app,
        "POST",
        "/mcp",
        Some(agent),
        Some(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
                    "params": {"name": name, "arguments": args}})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    if let Some(e) = r.json.get("error") {
        return (true, e["message"].clone());
    }
    let text = r.json["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string();
    let is_error = r.json["result"]["isError"] == true;
    (
        is_error,
        serde_json::from_str(&text).unwrap_or(Value::String(text)),
    )
}

async fn connect(app: &Router, t: &str, imap: &FakeImap, smtp_port: u16, access: &str) -> String {
    let r = send(
        app,
        "POST",
        "/api/connections",
        Some(t),
        Some(json!({
            "provider": "other", "account": imap.user, "password": imap.password,
            "services": ["mail"], "mail_agent_access": access,
            "servers": {"imap": {"host": "127.0.0.1", "port": imap.port, "tls": false},
                        "smtp": {"host": "127.0.0.1", "port": smtp_port, "tls": false}},
        })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["id"].as_str().unwrap().to_string()
}

async fn set_access(app: &Router, t: &str, id: &str, access: &str) {
    let r = send(
        app,
        "PATCH",
        &format!("/api/connections/{id}"),
        Some(t),
        Some(json!({"mail_agent_access": access})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

fn smtp_port(smtp: &fake_smtp::FakeSmtp) -> u16 {
    smtp.url.rsplit(':').next().unwrap().parse().unwrap()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn mail_tools_follow_each_accounts_access(db: PgPool) {
    let app = test_app(db.clone());
    let t = owner(&app).await;
    let agent = agent_token(&app, &t).await;
    let imap = FakeImap::start("ana@example.com", "app-pass").await;
    let smtp = fake_smtp::start().await;
    let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
    imap.deliver(
        mail(
            "m1",
            "Plombier Rossi <rossi@example.com>",
            "Devis salle de bain",
            Some("devis.pdf"),
        ),
        date,
    );
    imap.deliver(mail("m2", "Anna <anna@example.com>", "Samedi", None), date);

    // No account, no tools.
    assert!(tool_names(&app, &agent).await.is_empty());
    let id = connect(&app, &t, &imap, smtp_port(&smtp), "none").await;
    assert!(tool_names(&app, &agent).await.is_empty());
    let (err, _) = call(&app, &agent, "mail_search", json!({})).await;
    assert!(err, "access none: the tool doesn't exist");

    // Read: search and read, not draft.
    set_access(&app, &t, &id, "read").await;
    assert_eq!(tool_names(&app, &agent).await, ["mail_search", "mail_read"]);
    let (err, found) = call(&app, &agent, "mail_search", json!({"from": "rossi"})).await;
    assert!(!err, "{found}");
    let msgs = found["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 1, "{found}");
    assert_eq!(msgs[0]["subject"], "Devis salle de bain");
    assert_eq!(msgs[0]["attachments"], json!(["devis.pdf"]));
    let (_, all) = call(&app, &agent, "mail_search", json!({})).await;
    assert_eq!(all["messages"].as_array().unwrap().len(), 2);

    let mid = msgs[0]["id"].as_str().unwrap().to_string();
    let (err, read) = call(
        &app,
        &agent,
        "mail_read",
        json!({"id": mid, "save_attachments": true}),
    )
    .await;
    assert!(!err, "{read}");
    assert_eq!(read["text"], "Hello");
    assert_eq!(read["saved_to_inbox"][0]["filename"], "devis.pdf");
    let inbox = send(&app, "GET", "/api/inbox", Some(&t), None).await;
    assert!(
        inbox.json.to_string().contains("devis.pdf"),
        "{:?}",
        inbox.json
    );

    let (err, msg) = call(
        &app,
        &agent,
        "mail_draft",
        json!({"to": ["x@example.com"], "body": "hi"}),
    )
    .await;
    assert!(err, "read can't draft: {msg}");
    assert!(imap.appended().is_empty());

    // Draft: a reply lands in the Drafts folder, threaded.
    set_access(&app, &t, &id, "draft").await;
    assert_eq!(
        tool_names(&app, &agent).await,
        ["mail_search", "mail_read", "mail_draft"]
    );
    let (_, anna) = call(&app, &agent, "mail_search", json!({"subject": "samedi"})).await;
    let anna_id = anna["messages"][0]["id"].as_str().unwrap().to_string();
    let (err, d) = call(
        &app,
        &agent,
        "mail_draft",
        json!({"reply_to": anna_id, "body": "Samedi me va."}),
    )
    .await;
    assert!(!err, "{d}");
    assert_eq!(d["folder"], "Brouillons");
    let drafts = imap.appended();
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].0, "Brouillons");
    assert!(drafts[0].1.contains("\\Draft"));
    assert!(
        drafts[0].2.contains("To: anna@example.com"),
        "{}",
        drafts[0].2
    );
    assert!(drafts[0].2.contains("Subject: Re: Samedi"));
    assert!(drafts[0].2.contains("In-Reply-To: <m2@example.com>"));
    let (err, _) = call(
        &app,
        &agent,
        "mail_send",
        json!({"to": ["x@example.com"], "body": "hi"}),
    )
    .await;
    assert!(err, "draft can't send");

    // Send: prepared, waiting; nothing leaves until the member sends it.
    set_access(&app, &t, &id, "send").await;
    let (err, p) = call(
        &app,
        &agent,
        "mail_send",
        json!({"reply_to": anna_id, "body": "Samedi me va."}),
    )
    .await;
    assert!(!err, "{p}");
    assert_eq!(p["status"], "waiting_for_confirmation");
    let pid = p["pending_id"].as_str().unwrap().to_string();
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert!(smtp.messages().is_empty(), "nothing is sent by the tool");

    let out = send(&app, "GET", "/api/mail/outbox", Some(&t), None).await;
    assert_eq!(out.json.as_array().unwrap().len(), 1, "{:?}", out.json);
    assert_eq!(out.json[0]["to"], json!(["anna@example.com"]));
    assert_eq!(out.json[0]["account"], "ana@example.com");
    assert_eq!(out.json[0]["is_reply"], true);

    // Another member sees nothing and can't send it.
    let bob = member(&app, &t, "bob@example.com").await;
    let r = send(&app, "GET", "/api/mail/outbox", Some(&bob), None).await;
    assert_eq!(r.json, json!([]));
    for action in ["send", "cancel"] {
        let r = send(
            &app,
            "POST",
            &format!("/api/mail/outbox/{pid}/{action}"),
            Some(&bob),
            None,
        )
        .await;
        assert_eq!(r.status, 404, "{action}");
    }
    let bob_agent = agent_token(&app, &bob).await;
    assert!(tool_names(&app, &bob_agent).await.is_empty());
    let (err, _) = call(&app, &bob_agent, "mail_read", json!({"id": mid})).await;
    assert!(err);

    let r = send(
        &app,
        "POST",
        &format!("/api/mail/outbox/{pid}/send"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let sent = smtp.messages();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, ["anna@example.com"]);
    assert!(sent[0].data.contains("Samedi me va."));
    assert!(sent[0].data.contains("In-Reply-To: <m2@example.com>"));
    assert!(
        sent[0]
            .auth
            .as_deref()
            .is_some_and(|a| a.starts_with("AUTH PLAIN"))
    );
    let r = send(
        &app,
        "POST",
        &format!("/api/mail/outbox/{pid}/send"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 409, "only once");
    let out = send(&app, "GET", "/api/mail/outbox", Some(&t), None).await;
    assert_eq!(out.json, json!([]));

    // Cancelled, and expired, messages never leave.
    let (_, p) = call(
        &app,
        &agent,
        "mail_send",
        json!({"to": ["z@example.com"], "subject": "x", "body": "y"}),
    )
    .await;
    let pid = p["pending_id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        &format!("/api/mail/outbox/{pid}/cancel"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let r = send(
        &app,
        "POST",
        &format!("/api/mail/outbox/{pid}/send"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 409);
    let (_, p) = call(
        &app,
        &agent,
        "mail_send",
        json!({"to": ["z@example.com"], "subject": "x", "body": "y"}),
    )
    .await;
    let pid = p["pending_id"].as_str().unwrap().to_string();
    sqlx::query("UPDATE mail_outbox SET expires_at = now() - interval '1 minute' WHERE id = $1")
        .bind(pid.parse::<uuid::Uuid>().unwrap())
        .execute(&db)
        .await
        .unwrap();
    let r = send(
        &app,
        "POST",
        &format!("/api/mail/outbox/{pid}/send"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json);
    assert_eq!(smtp.messages().len(), 1);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn read_only_assistant_reads_at_most(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let kid = member(&app, &t, "kid@example.com").await;
    let me = send(&app, "GET", "/api/me", Some(&kid), None).await;
    let kid_id = me.json["user"]["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "PATCH",
        &format!("/api/households/current/members/{kid_id}/policy"),
        Some(&t),
        Some(json!({"assistant_can_write": false})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let imap = FakeImap::start("kid@example.com", "pw").await;
    let smtp = fake_smtp::start().await;
    connect(&app, &kid, &imap, smtp_port(&smtp), "send").await;
    let agent = agent_token(&app, &kid).await;
    assert_eq!(tool_names(&app, &agent).await, ["mail_search", "mail_read"]);
    let (err, _) = call(
        &app,
        &agent,
        "mail_send",
        json!({"to": ["a@example.com"], "body": "x"}),
    )
    .await;
    assert!(err);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_chat_yes_sends_and_no_cancels(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let agent = agent_token(&app, &t).await;
    let imap = FakeImap::start("ana@example.com", "app-pass").await;
    let smtp = fake_smtp::start().await;
    connect(&app, &t, &imap, smtp_port(&smtp), "send").await;

    let me = send(&app, "GET", "/api/me", Some(&t), None).await;
    let hid: uuid::Uuid = me.json["households"][0]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let uid: uuid::Uuid = me.json["user"]["id"].as_str().unwrap().parse().unwrap();
    // A Telegram chat linked to Ana, in French.
    sqlx::query(
        "INSERT INTO channel_links (id, household_id, user_id, channel, external_id, lang)
         VALUES ($1, $2, $3, 'telegram', '42', 'fr')",
    )
    .bind(uuid::Uuid::new_v4())
    .bind(hid)
    .bind(uid)
    .execute(&db)
    .await
    .unwrap();
    let ctx = homy_api::routes::channels::ctx(&state, hid);
    let say = |text: String| {
        let ctx = ctx.clone();
        async move {
            channels::handle(
                &ctx,
                Inbound {
                    channel: channels::TELEGRAM,
                    external_id: "42".into(),
                    name: "Ana".into(),
                    content: Content::Text(text),
                },
            )
            .await
            .unwrap()
            .replies
        }
    };

    let (_, p) = call(
        &app,
        &agent,
        "mail_send",
        json!({"to": ["anna@example.com"], "subject": "Samedi", "body": "Oui !"}),
    )
    .await;
    assert_eq!(p["status"], "waiting_for_confirmation", "{p}");
    assert_eq!(
        say("non".into()).await,
        ["D'accord, le message ne partira pas."]
    );
    assert!(smtp.messages().is_empty());

    call(
        &app,
        &agent,
        "mail_send",
        json!({"to": ["anna@example.com"], "subject": "Samedi", "body": "Oui !"}),
    )
    .await;
    assert_eq!(say("Oui".into()).await, ["C'est envoyé."]);
    assert_eq!(smtp.messages().len(), 1);
    let out = send(&app, "GET", "/api/mail/outbox", Some(&t), None).await;
    assert_eq!(out.json, json!([]));
}
