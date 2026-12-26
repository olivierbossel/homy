use crate::common;
use axum::{
    Router,
    body::Body,
    extract::{Path, State},
    http::Request,
    routing::{get, post},
};
use common::*;
use homy_core::channels::{telegram, whatsapp};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use uuid::Uuid;

#[derive(Default)]
pub struct Fake {
    pub updates: Vec<Value>,
    /// Updates for the next `getUpdates`, once `updates` are taken.
    later: Vec<Value>,
    pub sent: Vec<Value>,
    /// What the file server answers; a few bytes that aren't an image when empty.
    pub file: Vec<u8>,
}
pub type Shared = Arc<Mutex<Fake>>;

pub async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

/// A fake Telegram Bot API (and file server) recording what the bot sends.
pub async fn fake_telegram(fake: Shared) -> String {
    async fn method(
        State(f): State<Shared>,
        Path((_bot, method)): Path<(String, String)>,
        body: axum::Json<Value>,
    ) -> axum::Json<Value> {
        let mut f = f.lock().unwrap();
        let result = match method.as_str() {
            "getMe" => json!({"id": 1, "is_bot": true, "username": "homy_test_bot"}),
            "getUpdates" if f.updates.is_empty() => Value::Array(std::mem::take(&mut f.later)),
            "getUpdates" => Value::Array(std::mem::take(&mut f.updates)),
            "getFile" => json!({"file_id": "x", "file_path": "photos/file_7.jpg"}),
            "sendMessage" => {
                f.sent.push(body.0.clone());
                json!({"message_id": 1})
            }
            _ => json!(true),
        };
        axum::Json(json!({"ok": true, "result": result}))
    }
    let app = Router::new()
        .route("/{bot}/{method}", post(method))
        .route(
            "/file/{bot}/{*path}",
            get(|State(f): State<Shared>| async move {
                let f = f.lock().unwrap();
                if f.file.is_empty() {
                    vec![0x89u8, b'P', b'N', b'G', 1, 2, 3]
                } else {
                    f.file.clone()
                }
            }),
        )
        .with_state(fake);
    serve(app).await
}

/// A fake Graph API: media lookups, media bytes, and sent messages.
async fn fake_graph(fake: Shared) -> String {
    let base = Arc::new(Mutex::new(String::new()));
    let b2 = base.clone();
    let app = Router::new()
        .route(
            "/{phone}/messages",
            post(
                |State(f): State<Shared>, body: axum::Json<Value>| async move {
                    f.lock().unwrap().sent.push(body.0);
                    axum::Json(json!({"messages": [{"id": "wamid.1"}]}))
                },
            ),
        )
        .route(
            "/{media}",
            get(move |Path(media): Path<String>| {
                let base = b2.lock().unwrap().clone();
                async move { axum::Json(json!({"url": format!("{base}/media/{media}")})) }
            }),
        )
        .route("/media/{id}", get(|| async { b"%PDF-1.4 test".to_vec() }))
        .with_state(fake);
    let url = serve(app).await;
    *base.lock().unwrap() = url.clone();
    url
}

/// A fake Ollama: adds shopping items, then answers with the tool result.
pub async fn fake_ollama() -> String {
    let app = Router::new().route(
        "/api/chat",
        post(|axum::Json(body): axum::Json<Value>| async move {
            let last = body["messages"].as_array().and_then(|m| m.last().cloned()).unwrap_or_default();
            let message = if last["role"] == "tool" {
                json!({"role": "assistant", "content": format!("**Done**: {}", last["content"].as_str().unwrap_or(""))})
            } else {
                json!({"role": "assistant", "content": "", "tool_calls": [
                    {"function": {"name": "add_shopping_items", "arguments": {"text": "lait, 6 oeufs"}}}
                ]})
            };
            axum::Json(json!({"message": message, "done_reason": "stop"}))
        }),
    );
    serve(app).await
}

pub fn private(update_id: i64, chat: i64, message: Value) -> Value {
    let mut m = message;
    m["chat"] = json!({"id": chat, "type": "private"});
    m["from"] = json!({"id": chat, "first_name": "Claire", "language_code": "fr"});
    json!({"update_id": update_id, "message": m})
}

pub async fn household_id(app: &Router, token: &str) -> Uuid {
    let me = send(app, "GET", "/api/me", Some(token), None).await;
    me.json["households"][0]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn telegram_links_chats_and_routes_messages(db: PgPool) {
    let fake: Shared = Default::default();
    let tg_url = fake_telegram(fake.clone()).await;
    let (app, state) = test_app_with_state(db.clone(), &[("HOMY_TELEGRAM_API", &tg_url)]);
    let t = owner(&app).await;
    let hid = household_id(&app, &t).await;

    // Codes need a connected bot.
    let r = send(
        &app,
        "POST",
        "/api/channels/link-codes",
        Some(&t),
        Some(json!({"channel": "telegram"})),
    )
    .await;
    assert_eq!(r.status, 409);
    let r = send(
        &app,
        "PUT",
        "/api/channels/telegram",
        Some(&t),
        Some(json!({"token": "nope"})),
    )
    .await;
    assert_eq!(r.status, 400);
    let r = send(
        &app,
        "PUT",
        "/api/channels/telegram",
        Some(&t),
        Some(json!({"token": "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZ"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["telegram"]["username"], "homy_test_bot");

    let ai = fake_ollama().await;
    use_ollama(&app, &t, &ai).await;

    let code = send(
        &app,
        "POST",
        "/api/channels/link-codes",
        Some(&t),
        Some(json!({"channel": "telegram", "lang": "fr", "tz": "Europe/Zurich"})),
    )
    .await;
    assert_eq!(code.status, 201, "{:?}", code.json);
    let c = code.json["code"].as_str().unwrap().to_string();
    assert_eq!(
        code.json["url"],
        format!("https://t.me/homy_test_bot?start={c}")
    );

    let ctx = homy_api::routes::channels::ctx(&state, hid);
    let tg = telegram::Telegram::new(&tg_url, "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    let poll = |updates: Vec<Value>| {
        let (ctx, tg, fake) = (ctx.clone(), tg.clone(), fake.clone());
        async move {
            {
                let mut f = fake.lock().unwrap();
                f.updates = updates;
                f.sent.clear();
            }
            telegram::poll_once(&ctx, &tg, 0, Duration::ZERO)
                .await
                .unwrap();
            tokio::time::sleep(Duration::from_millis(150)).await;
            fake.lock()
                .unwrap()
                .sent
                .iter()
                .map(|m| m["text"].as_str().unwrap_or("").to_string())
                .collect::<Vec<_>>()
        }
    };

    // Unknown chat: only instructions.
    let sent = poll(vec![private(1, 42, json!({"text": "salut"}))]).await;
    assert!(
        sent[0].contains("Settings → Channels") && sent[0].contains("Réglages"),
        "{sent:?}"
    );
    // Groups are ignored.
    let mut group = private(2, -5, json!({"text": "hello"}));
    group["message"]["chat"]["type"] = json!("group");
    assert!(poll(vec![group]).await.is_empty());

    // Link with the code (replies now in French).
    let sent = poll(vec![private(3, 42, json!({"text": format!("/start {c}")}))]).await;
    assert!(sent[0].starts_with("C'est fait"), "{sent:?}");
    let (offset,): (i64,) =
        sqlx::query_as("SELECT telegram_offset FROM channel_settings WHERE household_id = $1")
            .bind(hid)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(offset, 4);

    // Text goes to the assistant, which adds the items; bold becomes HTML.
    let sent = poll(vec![private(
        4,
        42,
        json!({"text": "Ajoute du lait et 6 oeufs"}),
    )])
    .await;
    assert!(
        sent[0].starts_with("<b>Done</b>:") && sent[0].contains("Lait"),
        "{sent:?}"
    );
    let lists = send(&app, "GET", "/api/shopping/lists", Some(&t), None).await;
    assert_eq!(lists.json[0]["open_count"], 2);
    let convs = send(&app, "GET", "/api/assistant/conversations", Some(&t), None).await;
    assert_eq!(convs.json.as_array().unwrap().len(), 1);
    // The next message continues the same conversation; /new starts another.
    poll(vec![private(5, 42, json!({"text": "encore"}))]).await;
    let sent = poll(vec![private(6, 42, json!({"text": "/new"}))]).await;
    assert!(sent[0].starts_with("Nouvelle conversation"), "{sent:?}");
    poll(vec![private(7, 42, json!({"text": "et le pain"}))]).await;
    let convs = send(&app, "GET", "/api/assistant/conversations", Some(&t), None).await;
    assert_eq!(convs.json.as_array().unwrap().len(), 2);

    // A photo lands in the inbox; the follow-up says it is still being read (no worker here).
    let sent = poll(vec![private(
        8,
        42,
        json!({"photo": [{"file_id": "small", "file_size": 10}, {"file_id": "big", "file_size": 7}], "caption": "facture"}),
    )])
    .await;
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert!(
        sent[0].starts_with("Bien reçu") && sent[1].starts_with("Je lis encore"),
        "{sent:?}"
    );
    let inbox = send(&app, "GET", "/api/inbox", Some(&t), None).await;
    let item = &inbox.json["items"][0];
    assert_eq!(item["source"], "agent");
    assert_eq!(item["note"], "Telegram · Claire: facture");
    assert_eq!(item["filename"], "file_7.jpg");

    // Codes are single use, and expire.
    let sent = poll(vec![private(9, 43, json!({"text": format!("/start {c}")}))]).await;
    assert!(sent[0].contains("expired"), "{sent:?}");
    let code = send(
        &app,
        "POST",
        "/api/channels/link-codes",
        Some(&t),
        Some(json!({"channel": "telegram"})),
    )
    .await;
    let c2 = code.json["code"].as_str().unwrap().to_string();
    sqlx::query("UPDATE channel_link_codes SET expires_at = now() - interval '1 minute'")
        .execute(&db)
        .await
        .unwrap();
    let sent = poll(vec![private(10, 44, json!({"text": c2}))]).await;
    assert!(sent[0].contains("expired"), "{sent:?}");

    // Links are listed and removable; an unlinked chat is a stranger again.
    let links = send(&app, "GET", "/api/channels/links", Some(&t), None).await;
    assert_eq!(links.json.as_array().unwrap().len(), 1);
    assert_eq!(links.json[0]["display_name"], "Claire");
    let id = links.json[0]["id"].as_str().unwrap();
    let r = send(
        &app,
        "DELETE",
        &format!("/api/channels/links/{id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let sent = poll(vec![private(11, 42, json!({"text": "hello"}))]).await;
    assert!(sent[0].starts_with("Hi!"), "{sent:?}");

    // Members cannot change the bot.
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
    let r = send(&app, "DELETE", "/api/channels/telegram", Some(&kid), None).await;
    assert_eq!(r.status, 403);
    let r = send(&app, "GET", "/api/channels", Some(&kid), None).await;
    assert_eq!(r.json["telegram"]["configured"], true);
}

/// Telegram photos sent together, one a message with the same `media_group_id`.
fn album_photo(update_id: i64, group: &str, caption: &str) -> Value {
    private(
        update_id,
        42,
        json!({"media_group_id": group, "caption": caption,
               "photo": [{"file_id": format!("p{update_id}"), "file_size": 10}]}),
    )
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn telegram_albums_of_pages_become_one_scanned_document(db: PgPool) {
    let fake: Shared = Default::default();
    let tg_url = fake_telegram(fake.clone()).await;
    let (app, state) = test_app_with_state(db.clone(), &[("HOMY_TELEGRAM_API", &tg_url)]);
    let t = owner(&app).await;
    let hid = household_id(&app, &t).await;
    let r = send(
        &app,
        "PUT",
        "/api/channels/telegram",
        Some(&t),
        Some(json!({"token": "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZ"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let code = send(
        &app,
        "POST",
        "/api/channels/link-codes",
        Some(&t),
        Some(json!({"channel": "telegram", "lang": "fr", "tz": "Europe/Zurich"})),
    )
    .await;
    let c = code.json["code"].as_str().unwrap().to_string();
    let ctx = homy_api::routes::channels::ctx(&state, hid);
    let tg = telegram::Telegram::new(&tg_url, "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    let poll = |updates: Vec<Value>, later: Vec<Value>| {
        let (ctx, tg, fake) = (ctx.clone(), tg.clone(), fake.clone());
        async move {
            {
                let mut f = fake.lock().unwrap();
                f.updates = updates;
                f.later = later;
                f.sent.clear();
            }
            telegram::poll_once(&ctx, &tg, 0, Duration::ZERO)
                .await
                .unwrap();
            tokio::time::sleep(Duration::from_millis(150)).await;
            fake.lock()
                .unwrap()
                .sent
                .iter()
                .map(|m| m["text"].as_str().unwrap_or("").to_string())
                .collect::<Vec<_>>()
        }
    };
    poll(
        vec![private(1, 42, json!({"text": format!("/start {c}")}))],
        vec![],
    )
    .await;
    let inbox = || async {
        send(&app, "GET", "/api/inbox", Some(&t), None).await.json["items"]
            .as_array()
            .unwrap()
            .clone()
    };

    // Two photos of a page, the album cut across two batches: one scanned PDF of two pages.
    fake.lock().unwrap().file = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../homy-core/tests/fixtures/scan/invoice-photo.jpg"
    ))
    .unwrap();
    let sent = poll(
        vec![album_photo(2, "g1", "contrat")],
        vec![album_photo(3, "g1", "")],
    )
    .await;
    assert!(sent[0].starts_with("Bien reçu"), "{sent:?}");
    assert_eq!(
        sent.iter().filter(|s| s.starts_with("Bien reçu")).count(),
        1
    );
    let items = inbox().await;
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0]["mime"], "application/pdf");
    assert_eq!(items[0]["note"], "Telegram · Claire: contrat");
    let id = items[0]["id"].as_str().unwrap();
    let (status, _, pdf) = send_raw(
        &app,
        Request::get(format!("/api/inbox/{id}/file"))
            .header("authorization", format!("Bearer {t}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(pdf.windows(12).filter(|w| w == b"/Type /Page ").count(), 2);

    // Photos without a page in them stay photos, one item each.
    fake.lock().unwrap().file.clear();
    poll(
        vec![album_photo(4, "g2", ""), album_photo(5, "g2", "")],
        vec![],
    )
    .await;
    assert_eq!(inbox().await.len(), 3);
    let (offset,): (i64,) =
        sqlx::query_as("SELECT telegram_offset FROM channel_settings WHERE household_id = $1")
            .bind(hid)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(offset, 6);
}

async fn webhook(app: &Router, hid: Uuid, body: &Value, secret: Option<&str>) -> u16 {
    let raw = serde_json::to_vec(body).unwrap();
    let mut req = Request::post(format!("/api/channels/whatsapp/{hid}/webhook"))
        .header("content-type", "application/json");
    if let Some(s) = secret {
        req = req.header("x-hub-signature-256", whatsapp::sign(s, &raw));
    }
    send_raw(app, req.body(Body::from(raw)).unwrap()).await.0
}

fn wa_message(from: &str, message: Value) -> Value {
    let mut m = message;
    m["from"] = json!(from);
    json!({"object": "whatsapp_business_account", "entry": [{"changes": [{"value": {
        "messaging_product": "whatsapp",
        "contacts": [{"wa_id": from, "profile": {"name": "Marc"}}],
        "messages": [m]
    }}]}]})
}

async fn wait_sent(fake: &Shared, n: usize) -> Vec<String> {
    for _ in 0..40 {
        let sent: Vec<String> = fake
            .lock()
            .unwrap()
            .sent
            .iter()
            .map(|m| m["text"]["body"].as_str().unwrap_or("").to_string())
            .collect();
        if sent.len() >= n {
            return sent;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    fake.lock()
        .unwrap()
        .sent
        .iter()
        .map(|m| m.to_string())
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn whatsapp_webhook_verifies_and_handles_messages(db: PgPool) {
    let fake: Shared = Default::default();
    let graph = fake_graph(fake.clone()).await;
    let (app, _state) = test_app_with_state(db, &[("HOMY_WHATSAPP_API", &graph)]);
    let t = owner(&app).await;
    let hid = household_id(&app, &t).await;

    let r = send(
        &app,
        "PUT",
        "/api/channels/whatsapp",
        Some(&t),
        Some(json!({"phone_number_id": "1234567890", "access_token": "EAAG-test", "app_secret": "s3cret"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let verify = r.json["whatsapp"]["verify_token"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        r.json["whatsapp"]["webhook_path"],
        format!("/api/channels/whatsapp/{hid}/webhook")
    );

    let path =
        format!("/api/channels/whatsapp/{hid}/webhook?hub.mode=subscribe&hub.challenge=42abc");
    let (status, _, _) = send_raw(
        &app,
        Request::get(format!("{path}&hub.verify_token=wrong"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, 403);
    let (status, _, body) = send_raw(
        &app,
        Request::get(format!("{path}&hub.verify_token={verify}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!((status, body.as_slice()), (200, b"42abc".as_slice()));

    let code = send(
        &app,
        "POST",
        "/api/channels/link-codes",
        Some(&t),
        Some(json!({"channel": "whatsapp"})),
    )
    .await;
    let c = code.json["code"].as_str().unwrap().to_string();
    assert!(code.json["url"].is_null());

    let link = wa_message(
        "41790000000",
        json!({"type": "text", "text": {"body": format!("link {c}")}}),
    );
    assert_eq!(webhook(&app, hid, &link, None).await, 401);
    assert_eq!(webhook(&app, hid, &link, Some("forged")).await, 401);
    assert!(fake.lock().unwrap().sent.is_empty());
    assert_eq!(webhook(&app, hid, &link, Some("s3cret")).await, 200);
    let sent = wait_sent(&fake, 1).await;
    assert!(sent[0].starts_with("Done: this chat is linked"), "{sent:?}");
    assert_eq!(fake.lock().unwrap().sent[0]["to"], "41790000000");

    // A document goes to the inbox.
    fake.lock().unwrap().sent.clear();
    let doc = wa_message(
        "41790000000",
        json!({"type": "document", "document": {"id": "media1", "mime_type": "application/pdf", "filename": "facture.pdf"}}),
    );
    assert_eq!(webhook(&app, hid, &doc, Some("s3cret")).await, 200);
    let sent = wait_sent(&fake, 1).await;
    assert!(sent[0].starts_with("Got it"), "{sent:?}");
    let inbox = send(&app, "GET", "/api/inbox", Some(&t), None).await;
    assert_eq!(inbox.json["items"][0]["filename"], "facture.pdf");
    assert_eq!(inbox.json["items"][0]["note"], "WhatsApp · Marc");

    // A voice message is not a file for the inbox; no model listens here yet.
    fake.lock().unwrap().sent.clear();
    let voice = wa_message(
        "41790000000",
        json!({"type": "audio", "audio": {"id": "media2", "mime_type": "audio/ogg; codecs=opus", "voice": true}}),
    );
    assert_eq!(webhook(&app, hid, &voice, Some("s3cret")).await, 200);
    let sent = wait_sent(&fake, 1).await;
    assert!(sent[0].contains("write to me instead"), "{sent:?}");
    let inbox = send(&app, "GET", "/api/inbox", Some(&t), None).await;
    assert_eq!(inbox.json["items"].as_array().unwrap().len(), 1);

    // No AI configured: text gets a clear answer instead of an error.
    fake.lock().unwrap().sent.clear();
    let ask = wa_message(
        "41790000000",
        json!({"type": "text", "text": {"body": "what's due?"}}),
    );
    ai_off(&app, &t).await;
    assert_eq!(webhook(&app, hid, &ask, Some("s3cret")).await, 200);
    let sent = wait_sent(&fake, 1).await;
    assert!(sent[0].contains("no AI set up"), "{sent:?}");
}

// ---------------------------------------------------------------- WhatsApp bridge

const BRIDGE_SECRET: &str = "bridge-secret-0123456789";

#[derive(Default)]
struct FakeBridge {
    /// The spare phone was linked: sessions answer `connected`.
    linked: bool,
    sent: Vec<Value>,
    logged_out: bool,
    /// Calls without the right bearer.
    refused: usize,
}
type SharedBridge = Arc<Mutex<FakeBridge>>;

/// A fake `integrations/whatsapp-bridge`.
async fn fake_bridge(fake: SharedBridge) -> String {
    fn ok(h: &axum::http::HeaderMap, f: &mut FakeBridge) -> bool {
        let good = h.get("authorization").and_then(|v| v.to_str().ok())
            == Some(&format!("Bearer {BRIDGE_SECRET}"));
        if !good {
            f.refused += 1;
        }
        good
    }
    fn session(f: &FakeBridge) -> Value {
        if f.linked {
            json!({"state": "connected", "number": "41791112233", "name": "Homy Family"})
        } else {
            json!({"state": "pairing", "qr": "2@fake-qr"})
        }
    }
    use axum::http::{HeaderMap, StatusCode};
    use axum::response::IntoResponse;
    let app = Router::new()
        .route(
            "/sessions/{hid}",
            get(|State(f): State<SharedBridge>, h: HeaderMap| async move {
                let mut f = f.lock().unwrap();
                if !ok(&h, &mut f) {
                    return StatusCode::UNAUTHORIZED.into_response();
                }
                axum::Json(session(&f)).into_response()
            })
            .post(
                |State(f): State<SharedBridge>, h: HeaderMap, body: axum::Json<Value>| async move {
                    let mut f = f.lock().unwrap();
                    if !ok(&h, &mut f) {
                        return StatusCode::UNAUTHORIZED.into_response();
                    }
                    let mut s = session(&f);
                    if body["phone"].as_str().is_some_and(|p| !p.is_empty()) && !f.linked {
                        s["code"] = json!("ABCD-EFGH");
                    }
                    axum::Json(s).into_response()
                },
            )
            .delete(|State(f): State<SharedBridge>, h: HeaderMap| async move {
                let mut f = f.lock().unwrap();
                if !ok(&h, &mut f) {
                    return StatusCode::UNAUTHORIZED;
                }
                f.logged_out = true;
                f.linked = false;
                StatusCode::NO_CONTENT
            }),
        )
        .route(
            "/sessions/{hid}/send",
            post(
                |State(f): State<SharedBridge>, h: HeaderMap, body: axum::Json<Value>| async move {
                    let mut f = f.lock().unwrap();
                    if !ok(&h, &mut f) {
                        return StatusCode::UNAUTHORIZED;
                    }
                    f.sent.push(body.0);
                    StatusCode::NO_CONTENT
                },
            ),
        )
        .with_state(fake);
    serve(app).await
}

async fn from_bridge(app: &Router, hid: Uuid, body: &Value, secret: Option<&str>) -> u16 {
    let raw = serde_json::to_vec(body).unwrap();
    let mut req = Request::post(format!("/api/channels/whatsapp/{hid}/bridge"))
        .header("content-type", "application/json");
    if let Some(s) = secret {
        req = req.header("x-homy-signature", whatsapp::sign(s, &raw));
    }
    send_raw(app, req.body(Body::from(raw)).unwrap()).await.0
}

async fn bridge_sent(fake: &SharedBridge, n: usize) -> Vec<Value> {
    for _ in 0..60 {
        let sent = fake.lock().unwrap().sent.clone();
        if sent.len() >= n {
            return sent;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    fake.lock().unwrap().sent.clone()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn whatsapp_without_a_bridge_offers_only_the_business_api(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let r = send(&app, "GET", "/api/channels", Some(&t), None).await;
    assert_eq!(r.json["whatsapp"]["bridge_available"], false);
    assert_eq!(r.json["whatsapp"]["configured"], false);
    let r = send(
        &app,
        "POST",
        "/api/channels/whatsapp/pair",
        Some(&t),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json);
    let hid = household_id(&app, &t).await;
    let msg = json!({"from": "41790000000", "text": "hello"});
    assert_eq!(from_bridge(&app, hid, &msg, Some(BRIDGE_SECRET)).await, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn whatsapp_through_a_linked_spare_phone(db: PgPool) {
    let fake: SharedBridge = Default::default();
    let url = fake_bridge(fake.clone()).await;
    let (app, state) = test_app_with_state(
        db,
        &[
            ("HOMY_WA_BRIDGE_URL", &url),
            ("HOMY_WA_BRIDGE_SECRET", BRIDGE_SECRET),
        ],
    );
    let t = owner(&app).await;
    let hid = household_id(&app, &t).await;
    let r = send(&app, "GET", "/api/channels", Some(&t), None).await;
    assert_eq!(r.json["whatsapp"]["bridge_available"], true);

    // Pairing: a QR code first, or a code to type for a phone number.
    let r = send(
        &app,
        "POST",
        "/api/channels/whatsapp/pair",
        Some(&t),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["state"], "pairing");
    assert_eq!(r.json["qr"], "2@fake-qr");
    let r = send(
        &app,
        "POST",
        "/api/channels/whatsapp/pair",
        Some(&t),
        Some(json!({"phone": "12"})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/channels/whatsapp/pair",
        Some(&t),
        Some(json!({"phone": "+41 79 111 22 33"})),
    )
    .await;
    assert_eq!(r.json["code"], "ABCD-EFGH");
    // Not linked yet: members can't get a code.
    let r = send(
        &app,
        "POST",
        "/api/channels/link-codes",
        Some(&t),
        Some(json!({"channel": "whatsapp"})),
    )
    .await;
    assert_eq!(r.status, 409);
    // Messages for a household that isn't paired are refused.
    let hello = json!({"from": "41790000000", "name": "Marc", "text": "hello"});
    assert_eq!(
        from_bridge(&app, hid, &hello, Some(BRIDGE_SECRET)).await,
        404
    );

    // The phone scanned the code: the next poll stores the number.
    fake.lock().unwrap().linked = true;
    let r = send(&app, "GET", "/api/channels/whatsapp/pair", Some(&t), None).await;
    assert_eq!(r.json["state"], "connected");
    let r = send(&app, "GET", "/api/channels", Some(&t), None).await;
    assert_eq!(r.json["whatsapp"]["configured"], true, "{:?}", r.json);
    assert_eq!(r.json["whatsapp"]["mode"], "bridge");
    assert_eq!(r.json["whatsapp"]["number"], "41791112233");

    // A member's code opens WhatsApp with the message typed in.
    let code = send(
        &app,
        "POST",
        "/api/channels/link-codes",
        Some(&t),
        Some(json!({"channel": "whatsapp", "lang": "en"})),
    )
    .await;
    assert_eq!(code.status, 201, "{:?}", code.json);
    let c = code.json["code"].as_str().unwrap().to_string();
    assert_eq!(
        code.json["url"],
        format!("https://wa.me/41791112233?text=link%20{c}")
    );

    // Forged or unsigned messages are refused and nothing is sent.
    let link = json!({"from": "41790000000", "name": "Marc", "text": format!("link {c}")});
    assert_eq!(from_bridge(&app, hid, &link, None).await, 401);
    assert_eq!(from_bridge(&app, hid, &link, Some("forged")).await, 401);
    assert!(fake.lock().unwrap().sent.is_empty());
    assert_eq!(
        from_bridge(&app, hid, &link, Some(BRIDGE_SECRET)).await,
        200
    );
    let sent = bridge_sent(&fake, 1).await;
    assert_eq!(sent[0]["to"], "41790000000");
    assert!(
        sent[0]["text"]
            .as_str()
            .unwrap()
            .starts_with("Done: this chat is linked"),
        "{sent:?}"
    );

    // The assistant answers as the linked member; the reply goes back through the bridge.
    let ai = fake_ollama().await;
    use_ollama(&app, &t, &ai).await;
    fake.lock().unwrap().sent.clear();
    let ask = json!({"from": "41790000000", "name": "Marc", "text": "add milk"});
    assert_eq!(from_bridge(&app, hid, &ask, Some(BRIDGE_SECRET)).await, 200);
    let sent = bridge_sent(&fake, 1).await;
    // Markdown bold becomes WhatsApp bold.
    assert!(
        sent[0]["text"].as_str().unwrap().starts_with("*Done*"),
        "{sent:?}"
    );
    let lists = send(&app, "GET", "/api/shopping/lists", Some(&t), None).await;
    // The fake assistant added "lait, 6 oeufs" to the member's list.
    assert_eq!(lists.json[0]["open_count"], 2, "{:?}", lists.json);

    // A document lands in the member's inbox.
    fake.lock().unwrap().sent.clear();
    use base64::Engine;
    let doc = json!({"from": "41790000000", "name": "Marc", "caption": "bill",
        "file": {"filename": "facture.pdf", "mime": "application/pdf",
                 "data": base64::engine::general_purpose::STANDARD.encode(b"%PDF-1.4 test")}});
    assert_eq!(from_bridge(&app, hid, &doc, Some(BRIDGE_SECRET)).await, 200);
    let sent = bridge_sent(&fake, 1).await;
    assert!(
        sent[0]["text"].as_str().unwrap().starts_with("Got it"),
        "{sent:?}"
    );
    let inbox = send(&app, "GET", "/api/inbox", Some(&t), None).await;
    assert_eq!(inbox.json["items"][0]["filename"], "facture.pdf");
    assert_eq!(inbox.json["items"][0]["note"], "WhatsApp · Marc: bill");

    // A voice message doesn't; no model listens here yet.
    fake.lock().unwrap().sent.clear();
    let voice = json!({"from": "41790000000", "name": "Marc",
        "file": {"filename": "voice.ogg", "mime": "audio/ogg; codecs=opus", "voice": true,
                 "data": base64::engine::general_purpose::STANDARD.encode(b"OggS")}});
    assert_eq!(
        from_bridge(&app, hid, &voice, Some(BRIDGE_SECRET)).await,
        200
    );
    let sent = bridge_sent(&fake, 1).await;
    assert!(
        sent[0]["text"]
            .as_str()
            .unwrap()
            .contains("write to me instead"),
        "{sent:?}"
    );
    let inbox = send(&app, "GET", "/api/inbox", Some(&t), None).await;
    assert_eq!(inbox.json["items"].as_array().unwrap().len(), 1);

    // Digests go out through the bridge too.
    fake.lock().unwrap().sent.clear();
    let (user_id,): (Uuid,) = sqlx::query_as("SELECT user_id FROM channel_links")
        .fetch_one(&state.db)
        .await
        .unwrap();
    let n = homy_core::digests::deliver(&state.db, &state.config.channels, hid, user_id, "Today")
        .await
        .unwrap();
    assert_eq!(n, 1);
    assert_eq!(bridge_sent(&fake, 1).await[0]["to"], "41790000000");

    // Disconnecting unlinks the phone at the bridge.
    let r = send(&app, "DELETE", "/api/channels/whatsapp", Some(&t), None).await;
    assert_eq!(r.status, 204);
    assert!(fake.lock().unwrap().logged_out);
    let r = send(&app, "GET", "/api/channels", Some(&t), None).await;
    assert_eq!(r.json["whatsapp"]["configured"], false);
    assert_eq!(fake.lock().unwrap().refused, 0);
}
