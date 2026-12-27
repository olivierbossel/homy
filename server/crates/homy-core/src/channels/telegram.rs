//! Telegram Bot API: a small client, update handling and the long-polling loop.

use super::{
    ChannelCtx, Content, Inbound, Photo, TELEGRAM, describe_when_done, handle, telegram_html,
};
use crate::error::{Error, Result};
use bytes::Bytes;
use serde_json::{Value, json};
use std::time::Duration;

/// Largest file the Bot API lets a bot download.
const MAX_FILE: i64 = 20 * 1024 * 1024;

#[derive(Clone)]
pub struct Telegram {
    http: reqwest::Client,
    base: String,
    token: String,
}

impl Telegram {
    pub fn new(base: &str, token: &str) -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(60))
                .build()
                .unwrap_or_default(),
            base: base.trim_end_matches('/').to_string(),
            token: token.to_string(),
        }
    }

    async fn call(&self, method: &str, body: Value) -> Result<Value> {
        let resp = self
            .http
            .post(format!("{}/bot{}/{method}", self.base, self.token))
            .json(&body)
            .send()
            .await
            .map_err(|e| Error::Unavailable(format!("Telegram is unreachable: {e}")))?;
        let status = resp.status();
        let v: Value = resp.json().await.unwrap_or(Value::Null);
        if v["ok"].as_bool() != Some(true) {
            let desc = v["description"].as_str().unwrap_or("unknown error");
            return Err(if status.as_u16() == 401 || status.as_u16() == 404 {
                Error::validation("Telegram refused this bot token")
            } else {
                Error::Unavailable(format!("Telegram {method}: {desc}"))
            });
        }
        Ok(v["result"].clone())
    }

    /// The bot's username (checks the token).
    pub async fn get_me(&self) -> Result<String> {
        let me = self.call("getMe", json!({})).await?;
        Ok(me["username"].as_str().unwrap_or_default().to_string())
    }

    /// Polling and webhooks are exclusive; make sure no webhook is set.
    pub async fn delete_webhook(&self) -> Result<()> {
        self.call("deleteWebhook", json!({})).await.map(|_| ())
    }

    pub async fn get_updates(&self, offset: i64, timeout: u64) -> Result<Vec<Value>> {
        let v = self
            .call(
                "getUpdates",
                json!({"offset": offset, "timeout": timeout, "allowed_updates": ["message"]}),
            )
            .await?;
        Ok(v.as_array().cloned().unwrap_or_default())
    }

    pub async fn send_message(&self, chat_id: &str, text: &str) -> Result<()> {
        let html = telegram_html(text);
        let r = self
            .call(
                "sendMessage",
                json!({"chat_id": chat_id, "text": html, "parse_mode": "HTML",
                       "link_preview_options": {"is_disabled": true}}),
            )
            .await;
        if r.is_err() {
            // Fall back to plain text if Telegram rejects the markup.
            self.call("sendMessage", json!({"chat_id": chat_id, "text": text}))
                .await?;
        }
        Ok(())
    }

    pub async fn typing(&self, chat_id: &str) {
        let _ = self
            .call(
                "sendChatAction",
                json!({"chat_id": chat_id, "action": "typing"}),
            )
            .await;
    }

    pub async fn download(&self, file_id: &str) -> Result<(Bytes, String)> {
        let f = self.call("getFile", json!({"file_id": file_id})).await?;
        let path = f["file_path"]
            .as_str()
            .ok_or_else(|| Error::Unavailable("Telegram gave no file path".into()))?;
        let bytes = self
            .http
            .get(format!("{}/file/bot{}/{path}", self.base, self.token))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| Error::Unavailable(format!("Telegram download failed: {e}")))?
            .bytes()
            .await
            .map_err(|e| Error::Unavailable(format!("Telegram download failed: {e}")))?;
        Ok((bytes, path.to_string()))
    }
}

fn mime_of(name: &str) -> Option<String> {
    let ext = name.rsplit('.').next()?.to_lowercase();
    Some(
        match ext.as_str() {
            "jpg" | "jpeg" => "image/jpeg",
            "png" => "image/png",
            "webp" => "image/webp",
            "heic" => "image/heic",
            "pdf" => "application/pdf",
            "txt" => "text/plain",
            _ => return None,
        }
        .into(),
    )
}

/// Handle one update: private messages only. Replies are sent; inbox follow-ups run in the
/// background so the poller can move on.
pub async fn handle_update(
    ctx: &ChannelCtx,
    tg: &Telegram,
    update: &Value,
    follow_up: Duration,
) -> Result<()> {
    handle_updates(ctx, tg, std::slice::from_ref(update), follow_up).await
}

/// The file a message carries: its largest photo size, or a document. (file id, size, name, type)
fn attachment(msg: &Value) -> Option<(String, i64, String, Option<String>)> {
    if let Some(sizes) = msg["photo"].as_array() {
        sizes.last().map(|p| {
            (
                p["file_id"].as_str().unwrap_or_default().to_string(),
                p["file_size"].as_i64().unwrap_or(0),
                "photo.jpg".to_string(),
                Some("image/jpeg".to_string()),
            )
        })
    } else if msg["document"].is_object() {
        let d = &msg["document"];
        let name = d["file_name"].as_str().unwrap_or("document").to_string();
        let mime = d["mime_type"]
            .as_str()
            .map(String::from)
            .or_else(|| mime_of(&name));
        Some((
            d["file_id"].as_str().unwrap_or_default().to_string(),
            d["file_size"].as_i64().unwrap_or(0),
            name,
            mime,
        ))
    } else {
        None
    }
}

/// A voice message's file and size.
fn voice(msg: &Value) -> Option<(&str, i64)> {
    let v = &msg["voice"];
    Some((v["file_id"].as_str()?, v["file_size"].as_i64().unwrap_or(0)))
}

/// The album an update belongs to: Telegram sends each photo of an album as its own message,
/// with the same `media_group_id`. (chat, group)
fn album_of(update: &Value) -> Option<(i64, &str)> {
    let msg = &update["message"];
    Some((msg["chat"]["id"].as_i64()?, msg["media_group_id"].as_str()?))
}

/// Handle one message, or the messages of one album as one: its files arrive together.
async fn handle_updates(
    ctx: &ChannelCtx,
    tg: &Telegram,
    updates: &[Value],
    follow_up: Duration,
) -> Result<()> {
    let Some(first) = updates.first() else {
        return Ok(());
    };
    let msg = &first["message"];
    if msg.is_null() || msg["chat"]["type"].as_str() != Some("private") {
        return Ok(());
    }
    let chat_id = msg["chat"]["id"]
        .as_i64()
        .map(|i| i.to_string())
        .unwrap_or_default();
    if chat_id.is_empty() {
        return Ok(());
    }
    let from = &msg["from"];
    let name = [from["first_name"].as_str(), from["last_name"].as_str()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    // An album's caption is on one of its messages, usually the first.
    let caption = updates
        .iter()
        .filter_map(|u| u["message"]["caption"].as_str())
        .find(|c| !c.trim().is_empty())
        .unwrap_or_default()
        .to_string();

    tg.typing(&chat_id).await;
    let recording = match voice(msg) {
        Some((id, size)) if size <= MAX_FILE => Some(tg.download(id).await?.0),
        _ => None,
    };
    let mut files = Vec::new();
    for u in updates {
        let Some((id, size, filename, mime)) = attachment(&u["message"]) else {
            continue;
        };
        if size > MAX_FILE {
            tg.send_message(&chat_id, "This file is larger than 20 MB: send it from the app instead. / Ce fichier dépasse 20 Mo : envoyez-le depuis l'app.").await?;
            return Ok(());
        }
        let (bytes, path) = tg.download(&id).await?;
        let filename = if filename == "photo.jpg" {
            path.rsplit('/').next().unwrap_or("photo.jpg").to_string()
        } else {
            filename
        };
        let mime = mime.or_else(|| mime_of(&filename));
        files.push(Photo {
            filename,
            mime,
            bytes,
        });
    }
    let content = if let Some(recording) = recording {
        Content::Voice(recording)
    } else if files.len() > 1 {
        Content::Album {
            photos: files,
            caption,
        }
    } else if let Some(f) = files.pop() {
        Content::File {
            filename: f.filename,
            mime: f.mime,
            bytes: f.bytes,
            caption,
        }
    } else {
        Content::Text(msg["text"].as_str().unwrap_or_default().to_string())
    };

    let outcome = handle(
        ctx,
        Inbound {
            channel: TELEGRAM,
            external_id: chat_id.clone(),
            name,
            content,
        },
    )
    .await?;
    for r in &outcome.replies {
        tg.send_message(&chat_id, r).await?;
    }
    for watch in outcome.watch {
        let (ctx, tg, chat_id) = (ctx.clone(), tg.clone(), chat_id.clone());
        homy_logs::spawn(async move {
            match describe_when_done(&ctx.db, ctx.household_id, &watch, follow_up).await {
                Ok(text) => {
                    let _ = tg.send_message(&chat_id, &text).await;
                }
                Err(e) => tracing::warn!(error = %e, "telegram follow-up failed"),
            }
        });
    }
    Ok(())
}

/// How long to wait for the rest of an album cut at the end of a batch of updates.
const ALBUM_WAIT_SECS: u64 = 1;

/// Fetch and handle one batch of updates. Returns how many were handled.
pub async fn poll_once(
    ctx: &ChannelCtx,
    tg: &Telegram,
    timeout: u64,
    follow_up: Duration,
) -> Result<usize> {
    let (offset,): (i64,) =
        sqlx::query_as("SELECT telegram_offset FROM channel_settings WHERE household_id = $1")
            .bind(ctx.household_id)
            .fetch_one(&ctx.db)
            .await?;
    let mut updates = tg.get_updates(offset, timeout).await?;
    // An album at the end of the batch may go on in the next one: wait a moment for the rest.
    for _ in 0..3 {
        let Some(next) = updates
            .last()
            .filter(|u| album_of(u).is_some())
            .and_then(|u| u["update_id"].as_i64())
        else {
            break;
        };
        let more = tg.get_updates(next + 1, ALBUM_WAIT_SECS).await?;
        if more.is_empty() {
            break;
        }
        updates.extend(more);
    }
    let mut rest = updates.as_slice();
    while let Some(u) = rest.first() {
        // The update, with the ones after it from the same album.
        let len = match album_of(u) {
            Some(album) => rest
                .iter()
                .take_while(|v| album_of(v) == Some(album))
                .count(),
            None => 1,
        };
        let (group, after) = rest.split_at(len);
        rest = after;
        let Some(last) = group.last().and_then(|u| u["update_id"].as_i64()) else {
            continue;
        };
        // Store the offset first: a message that crashes the handler is not retried forever.
        sqlx::query("UPDATE channel_settings SET telegram_offset = $2 WHERE household_id = $1")
            .bind(ctx.household_id)
            .bind(last + 1)
            .execute(&ctx.db)
            .await?;
        if let Err(e) = handle_updates(ctx, tg, group, follow_up).await {
            tracing::warn!(household = %ctx.household_id, error = %e, "telegram update failed");
        }
    }
    Ok(updates.len())
}

/// Poll forever (until the task is aborted), backing off on errors.
pub async fn run(ctx: ChannelCtx, token: String) {
    let tg = Telegram::new(&ctx.apis.telegram, &token);
    let mut backoff = 1u64;
    tracing::info!(household = %ctx.household_id, "telegram bot polling");
    loop {
        match poll_once(&ctx, &tg, 25, Duration::from_secs(45)).await {
            Ok(_) => backoff = 1,
            Err(e) => {
                tracing::warn!(household = %ctx.household_id, error = %e, "telegram polling failed");
                tokio::time::sleep(Duration::from_secs(backoff)).await;
                backoff = (backoff * 2).min(60);
            }
        }
    }
}
