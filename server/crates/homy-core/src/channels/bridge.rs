//! WhatsApp through a linked spare phone: the client of `integrations/whatsapp-bridge`, which keeps
//! one linked device per household, forwards its chats here (signed) and sends our replies.

use super::{ChannelCtx, Content, Inbound, WHATSAPP, describe_when_done, handle, settings};
use crate::error::{Error, Result};
use base64::Engine;
use bytes::Bytes;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;
use utoipa::ToSchema;
use uuid::Uuid;

/// Where the bridge listens and the secret it shares with Homy.
#[derive(Debug, Clone)]
pub struct BridgeConfig {
    pub url: String,
    pub secret: String,
}

/// The household's linked device, as the bridge reports it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct WhatsappPairing {
    /// `none`, `pairing`, `connecting`, `connected` or `logged_out`.
    pub state: String,
    /// The QR code to scan from WhatsApp → Linked devices (rotates about every 20 s).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qr: Option<String>,
    /// The code to type in WhatsApp when pairing with a phone number instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The linked number, digits only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// The WhatsApp name of the linked number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct Bridge {
    http: reqwest::Client,
    url: String,
    secret: String,
}

impl Bridge {
    pub fn new(cfg: &BridgeConfig) -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(30))
                .build()
                .unwrap_or_default(),
            url: cfg.url.trim_end_matches('/').to_string(),
            secret: cfg.secret.clone(),
        }
    }

    fn session_url(&self, household_id: Uuid) -> String {
        format!("{}/sessions/{household_id}", self.url)
    }

    async fn call(&self, req: reqwest::RequestBuilder) -> Result<reqwest::Response> {
        let res =
            req.bearer_auth(&self.secret).send().await.map_err(|e| {
                Error::Unavailable(format!("the WhatsApp bridge doesn't answer: {e}"))
            })?;
        if res.status().is_success() {
            return Ok(res);
        }
        let status = res.status();
        let body: serde_json::Value = res.json().await.unwrap_or_default();
        let why = body["error"].as_str().unwrap_or("").to_string();
        Err(match status.as_u16() {
            401 => Error::Unavailable(
                "the WhatsApp bridge refused Homy: HOMY_WA_BRIDGE_SECRET differs on both sides"
                    .into(),
            ),
            409 => Error::Conflict(why),
            _ => Error::Unavailable(format!("WhatsApp bridge: {status} {why}")),
        })
    }

    /// Start linking (a QR code, or a pairing code for `phone`), or the current state if linked.
    pub async fn pair(&self, household_id: Uuid, phone: Option<&str>) -> Result<WhatsappPairing> {
        let req = self
            .http
            .post(self.session_url(household_id))
            .json(&json!({ "phone": phone.unwrap_or_default() }));
        self.call(req)
            .await?
            .json()
            .await
            .map_err(|e| Error::Unavailable(format!("WhatsApp bridge: {e}")))
    }

    pub async fn session(&self, household_id: Uuid) -> Result<WhatsappPairing> {
        self.call(self.http.get(self.session_url(household_id)))
            .await?
            .json()
            .await
            .map_err(|e| Error::Unavailable(format!("WhatsApp bridge: {e}")))
    }

    /// Unlink the device from the phone and forget it.
    pub async fn logout(&self, household_id: Uuid) -> Result<()> {
        self.call(self.http.delete(self.session_url(household_id)))
            .await?;
        Ok(())
    }

    pub async fn send_text(&self, household_id: Uuid, to: &str, text: &str) -> Result<()> {
        let req = self
            .http
            .post(format!("{}/send", self.session_url(household_id)))
            .json(&json!({ "to": to, "text": super::whatsapp_text(text) }));
        self.call(req).await?;
        Ok(())
    }
}

/// One message the bridge forwards.
#[derive(Debug, Deserialize)]
pub struct BridgeMessage {
    /// The sender's number (digits), or their WhatsApp id when the number is hidden.
    pub from: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub file: Option<BridgeFile>,
    #[serde(default)]
    pub caption: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BridgeFile {
    pub filename: String,
    #[serde(default)]
    pub mime: Option<String>,
    /// Base64.
    pub data: String,
    /// A voice message, not a file to keep.
    #[serde(default)]
    pub voice: bool,
}

/// Check the signature and that this household's WhatsApp goes through the bridge.
pub async fn authenticate(
    ctx: &ChannelCtx,
    body: &[u8],
    signature: Option<&str>,
) -> Result<Bridge> {
    let Some(cfg) = &ctx.apis.whatsapp_bridge else {
        return Err(Error::not_found("whatsapp bridge"));
    };
    if !super::whatsapp::verify_signature(&cfg.secret, body, signature) {
        return Err(Error::Unauthorized("bad signature".into()));
    }
    let s = settings(&ctx.db, ctx.household_id).await?;
    if s.whatsapp_mode != "bridge" || s.whatsapp_number.is_none() {
        return Err(Error::not_found("whatsapp channel"));
    }
    Ok(Bridge::new(cfg))
}

/// Handle a forwarded message and send the replies back through the bridge.
pub async fn process(ctx: ChannelCtx, bridge: Bridge, msg: BridgeMessage, follow_up: Duration) {
    if let Err(e) = message(&ctx, &bridge, msg, follow_up).await {
        tracing::warn!(household = %ctx.household_id, error = %e, "whatsapp bridge message failed");
    }
}

async fn message(
    ctx: &ChannelCtx,
    bridge: &Bridge,
    msg: BridgeMessage,
    follow_up: Duration,
) -> Result<()> {
    let from = msg.from.trim().to_string();
    if from.is_empty() {
        return Ok(());
    }
    let content = match msg.file {
        Some(f) => {
            let bytes = Bytes::from(
                base64::engine::general_purpose::STANDARD
                    .decode(f.data.as_bytes())
                    .map_err(|_| Error::validation("file data is not base64"))?,
            );
            if f.voice {
                Content::Voice(bytes)
            } else {
                Content::File {
                    bytes,
                    filename: f.filename,
                    mime: f.mime.filter(|m| !m.is_empty()),
                    caption: msg.caption.unwrap_or_default(),
                }
            }
        }
        None => Content::Text(msg.text.unwrap_or_default()),
    };
    let outcome = handle(
        ctx,
        Inbound {
            channel: WHATSAPP,
            external_id: from.clone(),
            name: msg.name,
            content,
        },
    )
    .await?;
    for r in &outcome.replies {
        bridge.send_text(ctx.household_id, &from, r).await?;
    }
    for watch in &outcome.watch {
        let text = describe_when_done(&ctx.db, ctx.household_id, watch, follow_up).await?;
        bridge.send_text(ctx.household_id, &from, &text).await?;
    }
    Ok(())
}
