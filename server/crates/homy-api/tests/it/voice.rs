//! Speaking to Homy: the app's microphone and voice messages, written down on this server or by an
//! online service. The speech model here is a stand-in that hears the same sentence every time.

use crate::channels::*;
use crate::common;
use axum::{Router, body::Body, http::Request, routing::post};
use common::*;
use homy_api::state::AppState;
use homy_core::channels::telegram;
use homy_models::audio;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::path::Path;
use std::time::Duration;

const SAID: &str = "Add milk to the shopping list";
/// A real voice message, as chat apps send them.
const VOICE: &[u8] = include_bytes!("../../../homy-models/tests/voice.ogg");

fn app(db: PgPool, name: &str, extra: &[(&str, &str)]) -> (Router, AppState) {
    let catalog =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../e2e/fixtures/models/catalog.json");
    let dir = std::env::temp_dir().join(format!("homy-voice-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut vars = vec![
        ("HOMY_DATA_DIR", dir.to_str().unwrap()),
        ("HOMY_MODEL_CATALOG", catalog.to_str().unwrap()),
        ("HOMY_AI_PROVIDER", "off"),
    ];
    vars.extend(extra);
    test_app_with_state(db, &vars)
}

async fn model_arrives(state: &AppState) {
    for _ in 0..200 {
        let missing =
            homy_core::models::download_defaults(&state.db, &state.models, &state.config.ai)
                .await
                .unwrap();
        if !missing {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the model never arrived");
}

async fn say(app: &Router, token: Option<&str>, recording: Vec<u8>) -> (u16, Value) {
    let mut req =
        Request::post("/api/assistant/voice").header("content-type", "application/octet-stream");
    if let Some(t) = token {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    let (status, _, body) = send_raw(app, req.body(Body::from(recording)).unwrap()).await;
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

async fn listening(app: &Router, token: &str) -> bool {
    let r = send(app, "GET", "/api/assistant/voice", Some(token), None).await;
    r.json["listening"].as_bool().unwrap()
}

fn speech(seconds: usize) -> Vec<u8> {
    let samples: Vec<f32> = (0..seconds * audio::RATE)
        .map(|i| (i as f32 * 0.1).sin() * 0.2)
        .collect();
    audio::wav(&samples)
}

async fn set_voice(app: &Router, token: &str, choice: Value) -> TestResponse {
    let path = "/api/ai/capabilities/voice";
    send(app, "PUT", path, Some(token), Some(choice)).await
}

/// A service with OpenAI's transcription API that always hears `text`.
async fn fake_service(text: &'static str) -> String {
    let url = serve(Router::new().route(
        "/v1/audio/transcriptions",
        post(move |body: axum::body::Bytes| async move {
            let body = String::from_utf8_lossy(&body).into_owned();
            assert!(body.contains("whisper-1") && body.contains("RIFF"));
            axum::Json(json!({ "text": text }))
        }),
    ))
    .await;
    format!("{url}/v1")
}

async fn add_service(app: &Router, token: &str, url: &str) -> Value {
    let r = send(
        app,
        "POST",
        "/api/ai/providers",
        Some(token),
        Some(json!({"kind": "compatible", "base_url": url, "model": "chat"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["id"].clone()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn members_speak_to_the_assistant(db: PgPool) {
    let (app, state) = app(db.clone(), "app", &[]);
    let t = owner(&app).await;
    // Before the model is here, members write.
    assert!(!listening(&app, &t).await);
    assert_eq!(say(&app, Some(&t), speech(1)).await.0, 409);

    model_arrives(&state).await;
    assert!(listening(&app, &t).await);
    assert_eq!(say(&app, None, speech(1)).await.0, 401);
    let (status, r) = say(&app, Some(&t), speech(2)).await;
    assert_eq!((status, r["text"].as_str()), (200, Some(SAID)), "{r:?}");
    let (status, r) = say(&app, Some(&t), VOICE.to_vec()).await;
    assert_eq!((status, r["text"].as_str()), (200, Some(SAID)), "{r:?}");
    // Over 30 seconds, it listens in several goes.
    let (_, r) = say(&app, Some(&t), speech(40)).await;
    assert_eq!(r["text"], format!("{SAID} {SAID}"));
    // Silence says nothing; a long or broken recording is refused.
    let (status, r) = say(&app, Some(&t), audio::wav(&[0.0; 16_000])).await;
    assert_eq!((status, r["text"].as_str()), (200, Some("")));
    assert_eq!(say(&app, Some(&t), speech(301)).await.0, 400);
    assert_eq!(say(&app, Some(&t), b"%PDF-1.7".to_vec()).await.0, 400);
    // Nothing is sent to the assistant before the member does.
    let c = send(&app, "GET", "/api/assistant/conversations", Some(&t), None).await;
    assert_eq!(c.json, json!([]));
    // The model works, says the test in Settings.
    let path = "/api/ai/capabilities/voice/test";
    let r = send(&app, "POST", path, Some(&t), None).await;
    assert_eq!(r.json["ok"], true, "{:?}", r.json);

    // A member the assistant is turned off for doesn't speak to it either.
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let r = register(&app, "kid@example.com", inv.json["code"].as_str()).await;
    let kid = r.json["token"].as_str().unwrap().to_string();
    assert!(listening(&app, &kid).await);
    assert_eq!(say(&app, Some(&kid), speech(1)).await.0, 200);
    sqlx::query(
        "UPDATE household_members SET ai_enabled = false
         WHERE user_id = (SELECT id FROM users WHERE email = 'kid@example.com')",
    )
    .execute(&db)
    .await
    .unwrap();
    assert!(!listening(&app, &kid).await);
    assert_eq!(say(&app, Some(&kid), speech(1)).await.0, 409);

    // The household can keep to writing.
    let r = set_voice(&app, &t, json!({"source": "simple"})).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert!(!listening(&app, &t).await);
    assert_eq!(say(&app, Some(&t), speech(1)).await.0, 409);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_online_service_listens_when_chosen(db: PgPool) {
    let (app, state) = app(db, "online", &[]);
    let t = owner(&app).await;
    model_arrives(&state).await;
    let url = fake_service(" Buy bread. ").await;
    let id = add_service(&app, &t, &url).await;
    // Adding it changes nothing.
    assert_eq!(say(&app, Some(&t), speech(1)).await.1["text"], SAID);
    let r = set_voice(&app, &t, json!({"source": "provider", "provider_id": id})).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(say(&app, Some(&t), speech(1)).await.1["text"], "Buy bread.");
    // Silence isn't sent.
    let quiet = say(&app, Some(&t), audio::wav(&[0.0; 16_000])).await;
    assert_eq!(quiet.1["text"], "");
    let path = "/api/ai/capabilities/voice/test";
    let r = send(&app, "POST", path, Some(&t), None).await;
    assert_eq!(r.json["ok"], true, "{:?}", r.json);

    // Services that answer but don't listen are refused.
    let ollama = send(
        &app,
        "POST",
        "/api/ai/providers",
        Some(&t),
        Some(json!({"kind": "ollama", "model": "m"})),
    )
    .await;
    let r = set_voice(
        &app,
        &t,
        json!({"source": "provider", "provider_id": ollama.json["id"]}),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn voice_messages_reach_the_assistant(db: PgPool) {
    let fake: Shared = Default::default();
    let tg_url = fake_telegram(fake.clone()).await;
    let (app, state) = app(db.clone(), "telegram", &[("HOMY_TELEGRAM_API", &tg_url)]);
    let t = owner(&app).await;
    let hid = household_id(&app, &t).await;
    let token = "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let r = send(
        &app,
        "PUT",
        "/api/channels/telegram",
        Some(&t),
        Some(json!({"token": token})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    use_ollama(&app, &t, &fake_ollama().await).await;
    let code = send(
        &app,
        "POST",
        "/api/channels/link-codes",
        Some(&t),
        Some(json!({"channel": "telegram", "lang": "fr"})),
    )
    .await;
    let code = code.json["code"].as_str().unwrap().to_string();

    let ctx = homy_api::routes::channels::ctx(&state, hid);
    let tg = telegram::Telegram::new(&tg_url, token);
    let poll = |update: Value| {
        let (ctx, tg, fake) = (ctx.clone(), tg.clone(), fake.clone());
        async move {
            {
                let mut f = fake.lock().unwrap();
                f.updates = vec![update];
                f.sent.clear();
            }
            telegram::poll_once(&ctx, &tg, 0, Duration::ZERO)
                .await
                .unwrap();
            let f = fake.lock().unwrap();
            f.sent[0]["text"].as_str().unwrap().to_string()
        }
    };
    let voice = json!({"voice": {"file_id": "v", "duration": 2, "mime_type": "audio/ogg", "file_size": 9000}});

    // A stranger's voice is not listened to.
    fake.lock().unwrap().file = VOICE.to_vec();
    let r = poll(private(1, 42, voice.clone())).await;
    assert!(r.contains("Réglages → Canaux"), "{r}");
    poll(private(2, 42, json!({"text": format!("/start {code}")}))).await;
    let r = poll(private(3, 42, voice.clone())).await;
    assert!(r.contains("écrivez-moi"), "{r}");

    // It says what it heard, then answers.
    model_arrives(&state).await;
    let r = poll(private(4, 42, voice.clone())).await;
    assert!(r.starts_with(&format!("« {SAID} »\n\n")), "{r}");
    assert!(r.contains("Lait"), "{r}");
    let c = send(&app, "GET", "/api/assistant/conversations", Some(&t), None).await;
    let id = c.json[0]["id"].as_str().unwrap();
    let path = format!("/api/assistant/conversations/{id}");
    let c = send(&app, "GET", &path, Some(&t), None).await;
    assert_eq!(c.json["messages"][0]["text"], SAID);
    // Nothing lands in the inbox, and the recording is not kept.
    let inbox = send(&app, "GET", "/api/inbox", Some(&t), None).await;
    assert_eq!(inbox.json["items"], json!([]));
    let blobs: i64 = sqlx::query_scalar("SELECT count(*) FROM files")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(blobs, 0);
    fake.lock().unwrap().file = b"not a recording".to_vec();
    let r = poll(private(5, 42, voice.clone())).await;
    assert!(r.starts_with("Je comprends"), "{r}");
    fake.lock().unwrap().file = audio::wav(&[0.0; 16_000]);
    let r = poll(private(6, 42, voice.clone())).await;
    assert!(r.starts_with("Je n'ai rien entendu"), "{r}");

    // A spoken yes doesn't send the message the assistant prepared; a spoken no drops it.
    sqlx::query(
        "WITH c AS (
             INSERT INTO connections (id, household_id, user_id, provider, account, credentials)
             SELECT gen_random_uuid(), $1, id, 'other', 'me@example.com', '' FROM users
             RETURNING id, user_id)
         INSERT INTO mail_outbox
             (id, household_id, user_id, connection_id, to_addrs, subject, body, expires_at)
         SELECT gen_random_uuid(), $1, user_id, id, '{x@example.com}', 'Hi', 'Hi',
                now() + interval '1 hour' FROM c",
    )
    .bind(hid)
    .execute(&db)
    .await
    .unwrap();
    let status =
        || sqlx::query_scalar::<_, String>("SELECT status FROM mail_outbox").fetch_one(&db);
    fake.lock().unwrap().file = VOICE.to_vec();
    let yes = add_service(&app, &t, &fake_service("Oui.").await).await;
    set_voice(&app, &t, json!({"source": "provider", "provider_id": yes})).await;
    let r = poll(private(7, 42, voice.clone())).await;
    assert!(r.contains("écrivez « oui »"), "{r}");
    assert_eq!(status().await.unwrap(), "pending");
    let no = add_service(&app, &t, &fake_service("Non.").await).await;
    set_voice(&app, &t, json!({"source": "provider", "provider_id": no})).await;
    let r = poll(private(8, 42, voice)).await;
    assert!(r.contains("ne partira pas"), "{r}");
    assert_eq!(status().await.unwrap(), "cancelled");
}
