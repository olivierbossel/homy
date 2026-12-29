use crate::common;
use axum::{
    Router,
    extract::{Path, State},
    routing::post,
};
use chrono::{Days, Utc};
use common::*;
use homy_core::digests;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

type Sent = Arc<Mutex<Vec<Value>>>;

/// A fake Telegram Bot API recording the messages the bot sends.
async fn fake_telegram(sent: Sent) -> String {
    async fn method(
        State(sent): State<Sent>,
        Path((_bot, method)): Path<(String, String)>,
        body: axum::Json<Value>,
    ) -> axum::Json<Value> {
        let result = match method.as_str() {
            "getMe" => json!({"id": 1, "is_bot": true, "username": "homy_test_bot"}),
            "sendMessage" => {
                sent.lock().unwrap().push(body.0.clone());
                json!({"message_id": 1})
            }
            _ => json!(true),
        };
        axum::Json(json!({"ok": true, "result": result}))
    }
    let app = Router::new()
        .route("/{bot}/{method}", post(method))
        .with_state(sent);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

async fn me(app: &Router, token: &str) -> (Uuid, Uuid) {
    let r = send(app, "GET", "/api/me", Some(token), None).await;
    (
        r.json["current_household_id"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap(),
        r.json["user"]["id"].as_str().unwrap().parse().unwrap(),
    )
}

async fn link_chat(db: &PgPool, household: Uuid, user: Uuid, chat: &str) {
    sqlx::query(
        "INSERT INTO channel_links (id, household_id, user_id, channel, external_id, lang, tz)
         VALUES ($1, $2, $3, 'telegram', $4, 'en', 'Europe/Zurich')",
    )
    .bind(Uuid::now_v7())
    .bind(household)
    .bind(user)
    .bind(chat)
    .execute(db)
    .await
    .unwrap();
}

async fn preview(app: &Router, token: &str) -> String {
    let r = send(app, "GET", "/api/me/digest/preview", Some(token), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["text"].as_str().unwrap_or_default().to_string()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn digests_are_built_per_member_and_sent_once(db: PgPool) {
    let sent: Sent = Default::default();
    let tg = fake_telegram(sent.clone()).await;
    let (app, state) = test_app_with_state(db.clone(), &[("HOMY_TELEGRAM_API", &tg)]);
    let t = owner(&app).await;
    let (hid, owner_id) = me(&app, &t).await;
    let r = send(
        &app,
        "PUT",
        "/api/channels/telegram",
        Some(&t),
        Some(json!({"token": "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZ"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str())
        .await
        .json["token"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, ana_id) = me(&app, &ana).await;
    for token in [&t, &ana] {
        send(
            &app,
            "PATCH",
            "/api/me/preferences",
            Some(token),
            Some(json!({"time_zone": "Europe/Zurich"})),
        )
        .await;
    }

    // Nothing to tell yet.
    assert_eq!(preview(&app, &t).await, "");

    // Today: a family event, Ana's private one, a bill due tomorrow, a chore.
    let today = Utc::now()
        .with_timezone(&chrono_tz::Europe::Zurich)
        .date_naive();
    let noon = |title: &str, space: &str| {
        json!({"title": title, "starts_at": format!("{today}T11:00:00Z"), "space": space,
               "tz": "Europe/Zurich"})
    };
    let r = send(
        &app,
        "POST",
        "/api/events",
        Some(&t),
        Some(noon("Dentist", "family")),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/events",
        Some(&ana),
        Some(noon("Ana's secret", "mine")),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/invoices",
        Some(&t),
        Some(
            json!({"payee": "Swisscom", "amount_minor": 4590, "currency": "CHF",
                    "due_date": (today + Days::new(1)).to_string()}),
        ),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/chores",
        Some(&t),
        Some(json!({"title": "Water the plants"})),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);

    let r = send(
        &app,
        "POST",
        "/api/todo/lists",
        Some(&t),
        Some(json!({"name": "Mine"})),
    )
    .await;
    let path = format!("/api/todo/lists/{}/tasks", r.json["id"].as_str().unwrap());
    let tasks = json!({"tasks": [
        {"title": "Call the plumber", "due_date": today, "due_time": "09:30"},
        {"title": "Taxes", "due_date": today - Days::new(3)},
        {"title": "Someday", "due_date": today + Days::new(30)},
    ]});
    let r = send(&app, "POST", &path, Some(&t), Some(tasks)).await;
    assert_eq!(r.status, 201, "{:?}", r.json);

    let text = preview(&app, &t).await;
    assert!(!text.contains("Someday"), "{text}");
    assert!(text.starts_with("**Good morning owner!"), "{text}");
    for want in [
        "**Calendar**",
        "12:00 Dentist",
        "**Bills**",
        "Swisscom · CHF 45.90 · due tomorrow",
        "**Chores**",
        "- Water the plants",
        "**To do**",
        "Taxes · late",
        "Call the plumber · today 09:30",
        "Settings → My account",
    ] {
        assert!(text.contains(want), "missing {want:?} in:\n{text}");
    }
    assert!(!text.contains("Ana's secret"), "{text}");

    // Ana has Invoices turned off: no Bills section; she sees her own event.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/households/current/members/{ana_id}/policy"),
        Some(&t),
        Some(json!({"disabled_apps": ["money"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let text = preview(&app, &ana).await;
    assert!(
        text.contains("Ana's secret") && !text.contains("Bills"),
        "{text}"
    );

    // Digests need a linked chat.
    let r = send(
        &app,
        "PUT",
        "/api/me/digest",
        Some(&ana),
        Some(json!({"every": "daily"})),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json);
    let r = send(&app, "POST", "/api/me/digest/send", Some(&ana), None).await;
    assert_eq!(r.status, 409);
    let r = send(
        &app,
        "PUT",
        "/api/me/digest",
        Some(&t),
        Some(json!({"every": "hourly"})),
    )
    .await;
    assert_eq!(r.status, 400);

    link_chat(&db, hid, owner_id, "4242").await;
    let r = send(&app, "POST", "/api/me/digest/send", Some(&t), None).await;
    assert_eq!(
        (r.status, r.json["sent"].as_i64()),
        (200, Some(1)),
        "{:?}",
        r.json
    );
    {
        let sent = sent.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0]["chat_id"], "4242");
        assert!(sent[0]["text"].as_str().unwrap().contains("<b>Bills</b>"));
    }

    // Turned on after its hour: the first one comes tomorrow, not now.
    let r = send(
        &app,
        "PUT",
        "/api/me/digest",
        Some(&t),
        Some(json!({"every": "daily", "hour": 0})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(
        (r.json["every"].as_str(), r.json["linked_chats"].as_i64()),
        (Some("daily"), Some(1))
    );
    let apis = &state.config.channels;
    assert_eq!(digests::run_due(&db, apis, Utc::now()).await.unwrap(), 0);

    // Due again (as if yesterday's was the last): two servers checking at once send it once.
    sqlx::query("UPDATE household_members SET digest_last_on = $1 WHERE user_id = $2")
        .bind(today - Days::new(1))
        .bind(owner_id)
        .execute(&db)
        .await
        .unwrap();
    sent.lock().unwrap().clear();
    let (a, b) = tokio::join!(
        digests::run_due(&db, apis, Utc::now()),
        digests::run_due(&db, apis, Utc::now())
    );
    assert_eq!(a.unwrap() + b.unwrap(), 1);
    assert_eq!(sent.lock().unwrap().len(), 1);
    assert_eq!(digests::run_due(&db, apis, Utc::now()).await.unwrap(), 0);

    // Chat apps turned off for a member: no digest for them.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/households/current/members/{ana_id}/policy"),
        Some(&t),
        Some(json!({"channels_allowed": false})),
    )
    .await;
    assert_eq!(r.status, 200);
    link_chat(&db, hid, ana_id, "777").await;
    let r = send(
        &app,
        "PUT",
        "/api/me/digest",
        Some(&ana),
        Some(json!({"every": "daily"})),
    )
    .await;
    assert_eq!(r.status, 403, "{:?}", r.json);
}
