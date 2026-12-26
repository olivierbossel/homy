//! WhatsApp Business Cloud API: webhook verification, message handling and replies.

use super::{
    ChannelCtx, Content, Inbound, WHATSAPP, describe_when_done, handle, settings, whatsapp_text,
};
use crate::error::{Error, Result};
use bytes::Bytes;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::time::Duration;

#[derive(Clone)]
pub struct WhatsApp {
    http: reqwest::Client,
    base: String,
    phone_id: String,
    token: String,
}

impl WhatsApp {
    pub fn new(base: &str, phone_id: &str, token: &str) -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(60))
                .build()
                .unwrap_or_default(),
            base: base.trim_end_matches('/').to_string(),
            phone_id: phone_id.to_string(),
            token: token.to_string(),
        }
    }

    pub async fn send_text(&self, to: &str, text: &str) -> Result<()> {
        self.http
            .post(format!("{}/{}/messages", self.base, self.phone_id))
            .bearer_auth(&self.token)
            .json(
                &json!({"messaging_product": "whatsapp", "to": to, "type": "text",
                          "text": {"body": whatsapp_text(text), "preview_url": false}}),
            )
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| Error::Unavailable(format!("WhatsApp send failed: {e}")))?;
        Ok(())
    }

    pub async fn download(&self, media_id: &str) -> Result<Bytes> {
        let fail = |e: reqwest::Error| Error::Unavailable(format!("WhatsApp download failed: {e}"));
        let meta: Value = self
            .http
            .get(format!("{}/{media_id}", self.base))
            .bearer_auth(&self.token)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(fail)?
            .json()
            .await
            .map_err(fail)?;
        let url = meta["url"]
            .as_str()
            .ok_or_else(|| Error::Unavailable("WhatsApp gave no media URL".into()))?;
        self.http
            .get(url)
            .bearer_auth(&self.token)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(fail)?
            .bytes()
            .await
            .map_err(fail)
    }
}

/// Check `X-Hub-Signature-256: sha256=<hex>` against the raw body.
pub fn verify_signature(app_secret: &str, body: &[u8], header: Option<&str>) -> bool {
    let Some(hex_sig) = header.and_then(|h| h.strip_prefix("sha256=")) else {
        return false;
    };
    let Ok(sig) = hex::decode(hex_sig.trim()) else {
        return false;
    };
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(app_secret.as_bytes()) else {
        return false;
    };
    mac.update(body);
    mac.verify_slice(&sig).is_ok()
}

/// Signature of a body, for tests and tools.
pub fn sign(app_secret: &str, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(app_secret.as_bytes()).expect("any key length");
    mac.update(body);
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

/// `hub.challenge` if the verify token matches this household's.
pub async fn challenge(
    ctx: &ChannelCtx,
    mode: &str,
    token: &str,
    challenge: &str,
) -> Result<String> {
    let s = settings(&ctx.db, ctx.household_id).await?;
    match s.whatsapp_verify_token {
        Some(v) if mode == "subscribe" && !token.is_empty() && v == token => {
            Ok(challenge.to_string())
        }
        _ => Err(Error::Forbidden("verify token mismatch".into())),
    }
}

/// Check the signature; the caller answers 200 and runs [`process`] in the background.
pub async fn authenticate(
    ctx: &ChannelCtx,
    body: &[u8],
    signature: Option<&str>,
) -> Result<WhatsApp> {
    let s = settings(&ctx.db, ctx.household_id).await?;
    let (Some(phone), Some(token), Some(secret)) =
        (s.whatsapp_phone_id, s.whatsapp_token, s.whatsapp_app_secret)
    else {
        return Err(Error::not_found("whatsapp channel"));
    };
    if !verify_signature(&secret, body, signature) {
        return Err(Error::Unauthorized("bad signature".into()));
    }
    Ok(WhatsApp::new(&ctx.apis.whatsapp, &phone, &token))
}

/// Handle every message of a webhook event.
pub async fn process(ctx: ChannelCtx, wa: WhatsApp, event: Value, follow_up: Duration) {
    for entry in event["entry"].as_array().into_iter().flatten() {
        for change in entry["changes"].as_array().into_iter().flatten() {
            let value = &change["value"];
            let names: Vec<(String, String)> = value["contacts"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| {
                    (
                        c["wa_id"].as_str().unwrap_or_default().to_string(),
                        c["profile"]["name"]
                            .as_str()
                            .unwrap_or_default()
                            .to_string(),
                    )
                })
                .collect();
            for m in value["messages"].as_array().into_iter().flatten() {
                if let Err(e) = message(&ctx, &wa, m, &names, follow_up).await {
                    tracing::warn!(household = %ctx.household_id, error = %e, "whatsapp message failed");
                }
            }
        }
    }
}

async fn message(
    ctx: &ChannelCtx,
    wa: &WhatsApp,
    m: &Value,
    names: &[(String, String)],
    follow_up: Duration,
) -> Result<()> {
    let from = m["from"].as_str().unwrap_or_default().to_string();
    if from.is_empty() {
        return Ok(());
    }
    let name = names
        .iter()
        .find(|(id, _)| *id == from)
        .map(|(_, n)| n.clone())
        .unwrap_or_default();
    let content = match m["type"].as_str().unwrap_or_default() {
        "text" => Content::Text(m["text"]["body"].as_str().unwrap_or_default().to_string()),
        kind @ ("image" | "document") => {
            let media = &m[kind];
            let id = media["id"].as_str().unwrap_or_default();
            let mime = media["mime_type"].as_str().map(String::from);
            let filename = media["filename"]
                .as_str()
                .map(String::from)
                .unwrap_or_else(|| {
                    let ext = match mime.as_deref() {
                        Some("image/png") => "png",
                        Some("application/pdf") => "pdf",
                        _ => "jpg",
                    };
                    format!("whatsapp.{ext}")
                });
            Content::File {
                filename,
                mime,
                bytes: wa.download(id).await?,
                caption: media["caption"].as_str().unwrap_or_default().to_string(),
            }
        }
        "audio" => {
            let id = m["audio"]["id"].as_str().unwrap_or_default();
            Content::Voice(wa.download(id).await?)
        }
        _ => Content::Text(String::new()),
    };
    let outcome = handle(
        ctx,
        Inbound {
            channel: WHATSAPP,
            external_id: from.clone(),
            name,
            content,
        },
    )
    .await?;
    for r in &outcome.replies {
        wa.send_text(&from, r).await?;
    }
    for watch in &outcome.watch {
        let text = describe_when_done(&ctx.db, ctx.household_id, watch, follow_up).await?;
        wa.send_text(&from, &text).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures() {
        let sig = sign("s3cret", b"{\"a\":1}");
        // The WhatsApp bridge (Go) signs the same way: see its main_test.go.
        assert_eq!(
            sig,
            "sha256=5910e62016ef5034272c926c27071992a465c2335cecf41851bda071577f4f6d"
        );
        assert!(verify_signature("s3cret", b"{\"a\":1}", Some(&sig)));
        assert!(!verify_signature("s3cret", b"{\"a\":2}", Some(&sig)));
        assert!(!verify_signature("other", b"{\"a\":1}", Some(&sig)));
        assert!(!verify_signature("s3cret", b"{}", None));
        assert!(!verify_signature("s3cret", b"{}", Some("sha256=zz")));
    }
}
