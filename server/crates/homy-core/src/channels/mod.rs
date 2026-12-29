//! Chat channels (Telegram, WhatsApp): settings, linking chats to members, and the shared
//! message handler that routes text to the assistant and files to the inbox.

pub mod bridge;
pub mod telegram;
pub mod whatsapp;

use crate::ai::AiDefaults;
use crate::assistant::{self, SendMessage};
use crate::auth::hash_token;
use crate::connections::outbox;
use crate::error::{Error, Result};
use crate::inbox::{self, InboxItem, Incoming};
use crate::storage::Stores;
use crate::{money, new_id};
use bytes::Bytes;
use chrono::{DateTime, Duration, Utc};
use homy_logs::{Entry, Level};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

pub const TELEGRAM: &str = "telegram";
pub const WHATSAPP: &str = "whatsapp";
const CODE_TTL_MINUTES: i64 = 15;

/// Base URLs of the external APIs (overridable for tests).
#[derive(Debug, Clone)]
pub struct Apis {
    pub telegram: String,
    pub whatsapp: String,
    /// The WhatsApp bridge (a linked spare phone), when the installation runs one.
    pub whatsapp_bridge: Option<bridge::BridgeConfig>,
}

/// Everything a channel needs to act for a household. Cheap to clone.
#[derive(Clone)]
pub struct ChannelCtx {
    pub db: PgPool,
    pub storage: Stores,
    pub ai: AiDefaults,
    /// Models downloaded to this server.
    pub models: std::sync::Arc<crate::models::Models>,
    pub apis: Apis,
    /// OAuth providers, for the assistant's mail tools.
    pub providers: crate::connections::oauth::Providers,
    pub household_id: Uuid,
}

// ---------------------------------------------------------------- settings

#[derive(Debug, Serialize, ToSchema)]
pub struct TelegramStatus {
    pub configured: bool,
    /// The bot's @username, without the @.
    pub username: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct WhatsappStatus {
    pub configured: bool,
    /// How the number is connected: `bridge` (a linked spare phone) or `cloud` (Meta's API).
    pub mode: String,
    /// The number members message, digits only, when known.
    pub number: Option<String>,
    /// This installation runs the WhatsApp bridge, so a spare phone can be linked.
    pub bridge_available: bool,
    pub phone_number_id: Option<String>,
    /// Paste into Meta's webhook settings (admins only).
    pub verify_token: Option<String>,
    /// Path of the webhook on this server, to append to its public address.
    pub webhook_path: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ChannelStatus {
    pub telegram: TelegramStatus,
    pub whatsapp: WhatsappStatus,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TelegramSetup {
    /// Bot token from @BotFather.
    pub token: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct WhatsappSetup {
    pub phone_number_id: String,
    pub access_token: String,
    pub app_secret: String,
}

#[derive(Debug, Default, FromRow)]
pub struct Settings {
    pub telegram_token: Option<String>,
    pub telegram_username: Option<String>,
    pub telegram_offset: i64,
    pub whatsapp_phone_id: Option<String>,
    pub whatsapp_token: Option<String>,
    pub whatsapp_app_secret: Option<String>,
    pub whatsapp_verify_token: Option<String>,
    pub whatsapp_mode: String,
    pub whatsapp_number: Option<String>,
}

impl Settings {
    /// Members can message the household's WhatsApp.
    pub fn whatsapp_ready(&self) -> bool {
        match self.whatsapp_mode.as_str() {
            "bridge" => self.whatsapp_number.is_some(),
            _ => self.whatsapp_token.is_some(),
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct WhatsappPair {
    /// Pair by typing a code on this phone number instead of scanning a QR code.
    pub phone: Option<String>,
}

pub async fn settings(db: &PgPool, household_id: Uuid) -> Result<Settings> {
    Ok(sqlx::query_as::<_, Settings>(
        "SELECT telegram_token, telegram_username, telegram_offset, whatsapp_phone_id,
                whatsapp_token, whatsapp_app_secret, whatsapp_verify_token, whatsapp_mode,
                whatsapp_number
         FROM channel_settings WHERE household_id = $1",
    )
    .bind(household_id)
    .fetch_optional(db)
    .await?
    .unwrap_or_default())
}

pub async fn status(
    db: &PgPool,
    apis: &Apis,
    household_id: Uuid,
    admin: bool,
) -> Result<ChannelStatus> {
    let s = settings(db, household_id).await?;
    let configured = s.whatsapp_ready();
    Ok(ChannelStatus {
        telegram: TelegramStatus {
            configured: s.telegram_token.is_some(),
            username: s.telegram_username,
        },
        whatsapp: WhatsappStatus {
            configured,
            mode: if s.whatsapp_mode == "bridge" {
                "bridge".into()
            } else {
                "cloud".into()
            },
            number: s.whatsapp_number,
            bridge_available: apis.whatsapp_bridge.is_some(),
            phone_number_id: s.whatsapp_phone_id,
            verify_token: if admin { s.whatsapp_verify_token } else { None },
            webhook_path: format!("/api/channels/whatsapp/{household_id}/webhook"),
        },
    })
}

async fn ensure_row(db: &PgPool, household_id: Uuid) -> Result<()> {
    sqlx::query("INSERT INTO channel_settings (household_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(household_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Check the token with Telegram, switch the bot to polling and store it.
pub async fn set_telegram(
    db: &PgPool,
    apis: &Apis,
    household_id: Uuid,
    input: TelegramSetup,
) -> Result<ChannelStatus> {
    let token = input.token.trim().to_string();
    if !token.contains(':') || token.len() < 20 || token.chars().any(char::is_whitespace) {
        return Err(Error::validation(
            "this doesn't look like a bot token from @BotFather",
        ));
    }
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM channel_settings
                        WHERE telegram_token = $1 AND household_id <> $2)",
    )
    .bind(&token)
    .bind(household_id)
    .fetch_one(db)
    .await?;
    if taken {
        return Err(Error::Conflict(
            "this bot is already connected to another household: create a bot for each household"
                .into(),
        ));
    }
    let tg = telegram::Telegram::new(&apis.telegram, &token);
    let username = tg.get_me().await?;
    tg.delete_webhook().await?;
    ensure_row(db, household_id).await?;
    sqlx::query(
        "UPDATE channel_settings
         SET telegram_token = $2, telegram_username = $3, telegram_offset = 0
         WHERE household_id = $1",
    )
    .bind(household_id)
    .bind(&token)
    .bind(&username)
    .execute(db)
    .await?;
    status(db, apis, household_id, true).await
}

pub async fn remove_telegram(db: &PgPool, household_id: Uuid) -> Result<()> {
    sqlx::query(
        "UPDATE channel_settings SET telegram_token = NULL, telegram_username = NULL
         WHERE household_id = $1",
    )
    .bind(household_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_whatsapp(
    db: &PgPool,
    apis: &Apis,
    household_id: Uuid,
    input: WhatsappSetup,
) -> Result<ChannelStatus> {
    let phone = input.phone_number_id.trim();
    if phone.is_empty() || !phone.chars().all(|c| c.is_ascii_digit()) {
        return Err(Error::validation(
            "the phone number id is the numeric id from Meta",
        ));
    }
    let token = input.access_token.trim();
    let secret = input.app_secret.trim();
    if token.is_empty() || secret.is_empty() {
        return Err(Error::validation(
            "the access token and app secret are required",
        ));
    }
    ensure_row(db, household_id).await?;
    let verify: String = {
        let mut r = rand::thread_rng();
        (0..24)
            .map(|_| char::from(b"abcdefghijkmnpqrstuvwxyz23456789"[r.gen_range(0..32)]))
            .collect()
    };
    sqlx::query(
        "UPDATE channel_settings
         SET whatsapp_phone_id = $2, whatsapp_token = $3, whatsapp_app_secret = $4,
             whatsapp_verify_token = COALESCE(whatsapp_verify_token, $5),
             whatsapp_mode = 'cloud', whatsapp_number = NULL
         WHERE household_id = $1",
    )
    .bind(household_id)
    .bind(phone)
    .bind(token)
    .bind(secret)
    .bind(verify)
    .execute(db)
    .await?;
    status(db, apis, household_id, true).await
}

/// Unlink the bridge's device for the household, if it had one; a bridge that is down is not an
/// error (the phone still shows the device, the member removes it there).
async fn unlink_bridge(apis: &Apis, household_id: Uuid) {
    if let Some(cfg) = &apis.whatsapp_bridge
        && let Err(e) = bridge::Bridge::new(cfg).logout(household_id).await
    {
        tracing::warn!(household = %household_id, error = %e, "could not unlink the WhatsApp device");
    }
}

pub async fn remove_whatsapp(db: &PgPool, apis: &Apis, household_id: Uuid) -> Result<()> {
    if settings(db, household_id).await?.whatsapp_mode == "bridge" {
        unlink_bridge(apis, household_id).await;
    }
    sqlx::query(
        "UPDATE channel_settings
         SET whatsapp_phone_id = NULL, whatsapp_token = NULL, whatsapp_app_secret = NULL,
             whatsapp_mode = 'cloud', whatsapp_number = NULL
         WHERE household_id = $1",
    )
    .bind(household_id)
    .execute(db)
    .await?;
    Ok(())
}

fn bridge_of(apis: &Apis) -> Result<bridge::Bridge> {
    apis.whatsapp_bridge
        .as_ref()
        .map(bridge::Bridge::new)
        .ok_or_else(|| {
            Error::Conflict(
                "this installation has no WhatsApp bridge: see “WhatsApp” in the self-hosting guide, \
                 or use the WhatsApp Business API"
                    .into(),
            )
        })
}

/// Store the number once the bridge says the spare phone is linked.
async fn sync_pairing(db: &PgPool, household_id: Uuid, p: &bridge::WhatsappPairing) -> Result<()> {
    if p.state != "connected" {
        return Ok(());
    }
    let Some(number) = p.number.as_deref().filter(|n| !n.is_empty()) else {
        return Ok(());
    };
    ensure_row(db, household_id).await?;
    sqlx::query(
        "UPDATE channel_settings SET whatsapp_mode = 'bridge', whatsapp_number = $2
         WHERE household_id = $1
           AND (whatsapp_mode <> 'bridge' OR whatsapp_number IS DISTINCT FROM $2)",
    )
    .bind(household_id)
    .bind(number)
    .execute(db)
    .await?;
    Ok(())
}

/// Start linking a spare phone through the bridge (admins): a QR code, or a code for `phone`.
pub async fn pair_whatsapp(
    db: &PgPool,
    apis: &Apis,
    household_id: Uuid,
    input: WhatsappPair,
) -> Result<bridge::WhatsappPairing> {
    let b = bridge_of(apis)?;
    let phone: Option<String> = input
        .phone
        .map(|p| p.chars().filter(char::is_ascii_digit).collect())
        .filter(|p: &String| !p.is_empty());
    if let Some(p) = &phone
        && !(7..=15).contains(&p.len())
    {
        return Err(Error::validation(
            "type the full number with its country code, like +41 79 123 45 67",
        ));
    }
    let p = b.pair(household_id, phone.as_deref()).await?;
    sync_pairing(db, household_id, &p).await?;
    Ok(p)
}

/// Where linking the spare phone stands; stores the number once it is linked.
pub async fn whatsapp_pairing(
    db: &PgPool,
    apis: &Apis,
    household_id: Uuid,
) -> Result<bridge::WhatsappPairing> {
    let p = bridge_of(apis)?.session(household_id).await?;
    sync_pairing(db, household_id, &p).await?;
    Ok(p)
}

/// Send `text` to a linked chat, through whatever the household uses for that channel.
pub async fn send_text(
    db: &PgPool,
    apis: &Apis,
    household_id: Uuid,
    channel: &str,
    to: &str,
    text: &str,
) -> Result<()> {
    homy_logs::outbound(
        channel_name(channel),
        "send message",
        deliver(db, apis, household_id, channel, to, text),
    )
    .await
}

fn channel_name(channel: &str) -> &'static str {
    match channel {
        TELEGRAM => TELEGRAM,
        WHATSAPP => WHATSAPP,
        _ => "chat",
    }
}

async fn deliver(
    db: &PgPool,
    apis: &Apis,
    household_id: Uuid,
    channel: &str,
    to: &str,
    text: &str,
) -> Result<()> {
    let s = settings(db, household_id).await?;
    match channel {
        TELEGRAM => match &s.telegram_token {
            Some(token) => {
                telegram::Telegram::new(&apis.telegram, token)
                    .send_message(to, text)
                    .await
            }
            None => Err(Error::Conflict("Telegram is not connected".into())),
        },
        WHATSAPP if s.whatsapp_mode == "bridge" => {
            bridge_of(apis)?.send_text(household_id, to, text).await
        }
        WHATSAPP => match (&s.whatsapp_phone_id, &s.whatsapp_token) {
            (Some(phone), Some(token)) => {
                whatsapp::WhatsApp::new(&apis.whatsapp, phone, token)
                    .send_text(to, text)
                    .await
            }
            _ => Err(Error::Conflict("WhatsApp is not connected".into())),
        },
        _ => Err(Error::validation("unknown channel")),
    }
}

// ---------------------------------------------------------------- linking

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewLinkCode {
    /// `telegram` or `whatsapp`.
    pub channel: String,
    /// Language of the replies in the chat (`en`, `fr`).
    pub lang: Option<String>,
    /// The member's IANA time zone.
    pub tz: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LinkCode {
    pub code: String,
    pub channel: String,
    pub expires_at: DateTime<Utc>,
    /// Opens the chat with the code typed in: a Telegram `start` link, or a `wa.me` link when the
    /// household's WhatsApp number is known.
    pub url: Option<String>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct ChannelLink {
    pub id: Uuid,
    pub channel: String,
    pub display_name: String,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: Option<DateTime<Utc>>,
}

fn check_channel(c: &str) -> Result<&'static str> {
    match c {
        TELEGRAM => Ok(TELEGRAM),
        WHATSAPP => Ok(WHATSAPP),
        _ => Err(Error::validation("channel must be telegram or whatsapp")),
    }
}

fn lang_of(l: Option<&str>) -> &'static str {
    match l.map(|l| l.trim().to_lowercase()) {
        Some(l) if l.starts_with("fr") => "fr",
        _ => "en",
    }
}

pub async fn create_code(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    input: NewLinkCode,
) -> Result<LinkCode> {
    let channel = check_channel(input.channel.trim())?;
    if !crate::members::policy_of(db, household_id, user_id)
        .await?
        .channels_allowed
    {
        return Err(Error::Forbidden(
            "chat channels are turned off for you; the household owner can turn them on".into(),
        ));
    }
    let s = settings(db, household_id).await?;
    let configured = match channel {
        TELEGRAM => s.telegram_token.is_some(),
        _ => s.whatsapp_ready(),
    };
    if !configured {
        return Err(Error::Conflict(format!(
            "{channel} is not set up yet: an admin connects it in Settings → Channels"
        )));
    }
    let tz = input.tz.unwrap_or_else(|| "UTC".into());
    crate::calendar::parse_tz(&tz)?;
    let expires_at = Utc::now() + Duration::minutes(CODE_TTL_MINUTES);
    // Drop this member's older codes; one live code at a time is enough.
    sqlx::query(
        "DELETE FROM channel_link_codes
         WHERE household_id = $1 AND (user_id = $2 OR expires_at < now())",
    )
    .bind(household_id)
    .bind(user_id)
    .execute(db)
    .await?;
    for _ in 0..5 {
        let code = format!("{:06}", rand::thread_rng().gen_range(0..1_000_000));
        let inserted = sqlx::query(
            "INSERT INTO channel_link_codes (household_id, code_hash, user_id, channel, lang, tz, expires_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING",
        )
        .bind(household_id)
        .bind(hash_token(&code))
        .bind(user_id)
        .bind(channel)
        .bind(lang_of(input.lang.as_deref()))
        .bind(&tz)
        .bind(expires_at)
        .execute(db)
        .await?
        .rows_affected();
        if inserted == 1 {
            let url = match channel {
                TELEGRAM => s
                    .telegram_username
                    .as_ref()
                    .map(|u| format!("https://t.me/{u}?start={code}")),
                _ => s
                    .whatsapp_number
                    .as_ref()
                    .filter(|_| s.whatsapp_ready())
                    .map(|n| format!("https://wa.me/{n}?text=link%20{code}")),
            };
            return Ok(LinkCode {
                code,
                channel: channel.into(),
                expires_at,
                url,
            });
        }
    }
    Err(Error::internal("could not allocate a link code"))
}

pub async fn links(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<Vec<ChannelLink>> {
    Ok(sqlx::query_as::<_, ChannelLink>(
        "SELECT id, channel, display_name, created_at, last_seen_at FROM channel_links
         WHERE household_id = $1 AND user_id = $2 ORDER BY created_at",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_all(db)
    .await?)
}

pub async fn delete_link(db: &PgPool, household_id: Uuid, user_id: Uuid, id: Uuid) -> Result<()> {
    let r = sqlx::query(
        "DELETE FROM channel_links WHERE id = $1 AND household_id = $2 AND user_id = $3",
    )
    .bind(id)
    .bind(household_id)
    .bind(user_id)
    .execute(db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("link"));
    }
    Ok(())
}

// ---------------------------------------------------------------- messages

/// A message from a chat, already downloaded.
pub struct Inbound {
    pub channel: &'static str,
    /// Telegram chat id or WhatsApp phone number.
    pub external_id: String,
    pub name: String,
    pub content: Content,
}

pub enum Content {
    Text(String),
    File {
        filename: String,
        mime: Option<String>,
        bytes: Bytes,
        caption: String,
    },
    /// A voice message.
    Voice(Bytes),
    /// Photos sent together (a Telegram album).
    Album {
        photos: Vec<Photo>,
        caption: String,
    },
}

/// One photo of an album.
pub struct Photo {
    pub filename: String,
    pub mime: Option<String>,
    pub bytes: Bytes,
}

/// What to send back. `watch` asks the adapter to report on inbox items once they are read.
#[derive(Debug, Default)]
pub struct Outcome {
    pub replies: Vec<String>,
    pub watch: Vec<Watch>,
}

#[derive(Debug, Clone)]
pub struct Watch {
    pub item_id: Uuid,
    pub lang: &'static str,
}

#[derive(FromRow)]
struct Link {
    id: Uuid,
    user_id: Uuid,
    lang: String,
    tz: String,
    conversation_id: Option<Uuid>,
}

fn t(lang: &str, key: &str) -> &'static str {
    let fr = lang == "fr";
    match key {
        "not_linked" if fr => {
            "Bonjour ! Pour utiliser Homy ici, ouvrez Homy → Réglages → Canaux, touchez « Relier » et envoyez-moi le code."
        }
        "not_linked" => {
            "Hi! To use Homy here, open Homy → Settings → Channels, tap “Link”, and send me the code."
        }
        "linked" if fr => {
            "C'est fait : ce chat est relié à Homy. Posez une question, ou envoyez une photo de facture ou un PDF."
        }
        "linked" => {
            "Done: this chat is linked to Homy. Ask me anything, or send a photo of a bill or a PDF."
        }
        "bad_code" if fr => {
            "Ce code n'est pas valable ou a expiré. Créez-en un nouveau dans Homy → Réglages → Canaux."
        }
        "bad_code" => {
            "That code isn't valid or has expired. Create a new one in Homy → Settings → Channels."
        }
        "new" if fr => "Nouvelle conversation. Je vous écoute.",
        "new" => "New conversation. What can I do for you?",
        "reading" if fr => "Bien reçu, je lis le document…",
        "reading" => "Got it, reading it now…",
        "no_ai" if fr => {
            "Homy n'a pas encore d'IA configurée : un admin peut l'activer dans Réglages → IA. Les photos et PDF restent bienvenus, ils arrivent dans la boîte de réception."
        }
        "no_ai" => {
            "Homy has no AI set up yet: an admin can turn it on in Settings → AI. Photos and PDFs still work, they land in the inbox."
        }
        "error" if fr => "Désolé, quelque chose n'a pas marché. Réessayez dans un instant.",
        "error" => "Sorry, something went wrong. Try again in a moment.",
        "channels_off" if fr => {
            "Le chat avec Homy est désactivé pour vous. Le propriétaire du foyer peut l'activer dans Réglages → Membres."
        }
        "channels_off" => {
            "Chat with Homy is turned off for you. The household owner can turn it on in Settings → Members."
        }
        "ai_off" if fr => {
            "L'assistant est désactivé pour vous. Les photos et PDF restent bienvenus, ils arrivent dans la boîte de réception."
        }
        "ai_off" => {
            "The assistant is turned off for you. Photos and PDFs still work, they land in the inbox."
        }
        "limit" if fr => {
            "Vous avez utilisé vos messages à l'assistant pour ce mois. Le propriétaire du foyer peut augmenter la limite dans Réglages → Membres."
        }
        "limit" => {
            "You've used this month's assistant messages. The household owner can raise the limit in Settings → Members."
        }
        "mail_sent" if fr => "C'est envoyé.",
        "mail_sent" => "Sent.",
        "mail_cancelled" if fr => "D'accord, le message ne partira pas.",
        "mail_cancelled" => "OK, the message won't be sent.",
        "mail_failed" if fr => "Le message n'est pas parti : ",
        "mail_failed" => "The message wasn't sent: ",
        "unsupported" if fr => {
            "Je comprends le texte, les messages vocaux, les photos et les documents."
        }
        "unsupported" => "I understand text, voice messages, photos and documents.",
        "no_voice" if fr => {
            "Je ne peux pas écouter les messages vocaux pour l'instant : écrivez-moi."
        }
        "no_voice" => "I can't listen to voice messages for now: write to me instead.",
        "voice_empty" if fr => "Je n'ai rien entendu dans ce message. Réessayez, ou écrivez-moi.",
        "voice_empty" => "I couldn't hear anything in that message. Try again, or write to me.",
        "voice_long" if fr => "Ce message est trop long : j'écoute jusqu'à cinq minutes.",
        "voice_long" => "That message is too long: I listen to five minutes at most.",
        "write_yes" if fr => "Pour envoyer le message préparé, écrivez « oui ».",
        "write_yes" => "To send the prepared message, write “yes”.",
        _ => "",
    }
}

/// A yes (`Some(true)`) or a no (`Some(false)`) on its own, in English or French.
fn confirmation(text: &str) -> Option<bool> {
    let w = text
        .trim()
        .trim_end_matches(['.', '!'])
        .trim()
        .to_lowercase();
    match w.as_str() {
        "yes" | "y" | "oui" | "ok" | "send" | "send it" | "envoie" | "envoie-le" | "envoyer" => {
            Some(true)
        }
        "no" | "n" | "non" | "cancel" | "annule" | "annuler" => Some(false),
        _ => None,
    }
}

/// Handle one message from a chat of `ctx.household_id`.
pub async fn handle(ctx: &ChannelCtx, msg: Inbound) -> Result<Outcome> {
    let channel = msg.channel;
    homy_logs::subtrace(|d| d.household_id = Some(ctx.household_id), async {
        let started = std::time::Instant::now();
        let r = answer(ctx, msg).await;
        let e = match &r {
            Ok(_) => Entry::new(
                Level::Info,
                "chat.message",
                format!("{channel} message handled"),
            ),
            Err(e) => Entry::new(
                Level::Error,
                "chat.failed",
                format!("{channel} message not handled: {e}"),
            )
            .code(e.code()),
        };
        e.took(started.elapsed()).with("channel", channel).record();
        r
    })
    .await
}

async fn answer(ctx: &ChannelCtx, msg: Inbound) -> Result<Outcome> {
    let db = &ctx.db;
    let link = sqlx::query_as::<_, Link>(
        "UPDATE channel_links SET last_seen_at = now(),
                display_name = CASE WHEN $4 = '' THEN display_name ELSE $4 END
         WHERE household_id = $1 AND channel = $2 AND external_id = $3
         RETURNING id, user_id, lang, tz, conversation_id",
    )
    .bind(ctx.household_id)
    .bind(msg.channel)
    .bind(&msg.external_id)
    .bind(&msg.name)
    .fetch_optional(db)
    .await?;

    let reply = |s: &str| Outcome {
        replies: vec![s.to_string()],
        watch: Vec::new(),
    };

    let Some(link) = link else {
        // Not linked: only a link code is understood.
        if let Content::Text(text) = &msg.content
            && let Some(code) = link_code(text)
        {
            return link_chat(ctx, &msg, &code).await;
        }
        return Ok(reply(t("en", "not_linked")).with_fr_hint());
    };
    let lang = lang_of(Some(&link.lang));
    let member = match crate::members::context(db, ctx.household_id, link.user_id).await {
        Ok(m) => m,
        // No longer a member of this household.
        Err(Error::NotFound(_)) => return Ok(reply(t(lang, "not_linked"))),
        Err(e) => return Err(e),
    };
    if !member.policy.channels_allowed {
        return Ok(reply(t(lang, "channels_off")));
    }

    match msg.content {
        Content::Voice(recording) => {
            if let Some(b) = blocked(ctx, link.user_id).await? {
                return Ok(reply(t(lang, b)));
            }
            let heard = crate::voice::hear(
                db,
                ctx.household_id,
                &ctx.ai,
                &ctx.models,
                recording,
                Some(lang),
            )
            .await;
            use crate::voice::Heard;
            let words = match heard {
                Ok(Heard::Words(w)) => w,
                Ok(Heard::Nothing) => return Ok(reply(t(lang, "voice_empty"))),
                Ok(Heard::TooLong) => return Ok(reply(t(lang, "voice_long"))),
                Ok(Heard::Unreadable) => return Ok(reply(t(lang, "unsupported"))),
                Ok(Heard::NotListening) => return Ok(reply(t(lang, "no_voice"))),
                Err(e) => {
                    tracing::warn!(error = %e, "could not listen to a voice message");
                    return Ok(reply(t(lang, "error")));
                }
            };
            // A misheard word must not send a mail: that yes is written.
            if confirmation(&words) == Some(true)
                && !outbox::pending(db, ctx.household_id, link.user_id)
                    .await?
                    .is_empty()
            {
                return Ok(reply(t(lang, "write_yes")));
            }
            let quote = if lang == "fr" {
                format!("« {words} »")
            } else {
                format!("“{words}”")
            };
            let mut outcome = Box::pin(answer(
                ctx,
                Inbound {
                    content: Content::Text(words),
                    ..msg
                },
            ))
            .await?;
            // Say what was understood: the member sees at once when it is wrong.
            if let Some(first) = outcome.replies.first_mut() {
                *first = format!("{quote}\n\n{first}");
            }
            Ok(outcome)
        }
        Content::Text(text) => {
            let text = text.trim();
            if text.is_empty() {
                return Ok(reply(t(lang, "unsupported")));
            }
            if matches!(
                text.to_lowercase().as_str(),
                "/new" | "/start" | "new" | "/nouveau"
            ) {
                sqlx::query("UPDATE channel_links SET conversation_id = NULL WHERE id = $1")
                    .bind(link.id)
                    .execute(db)
                    .await?;
                return Ok(reply(t(lang, "new")));
            }
            if link_code(text).is_some() {
                return Ok(reply(t(lang, "linked")));
            }
            // Yes or no to the one message the assistant prepared: only the member sends mail.
            if let Some(yes) = confirmation(text) {
                let waiting = outbox::pending(db, ctx.household_id, link.user_id).await?;
                if let [m] = waiting.as_slice() {
                    if !yes {
                        outbox::cancel(db, ctx.household_id, link.user_id, m.id).await?;
                        return Ok(reply(t(lang, "mail_cancelled")));
                    }
                    return Ok(
                        match outbox::send(
                            db,
                            &ctx.providers,
                            ctx.storage.key(),
                            ctx.household_id,
                            link.user_id,
                            m.id,
                        )
                        .await
                        {
                            Ok(_) => reply(t(lang, "mail_sent")),
                            Err(e) => reply(&format!("{}{e}", t(lang, "mail_failed"))),
                        },
                    );
                }
            }
            if let Some(b) = blocked(ctx, link.user_id).await? {
                return Ok(reply(t(lang, b)));
            }
            let sent = assistant::send(
                db,
                &ctx.ai,
                &ctx.models,
                &member,
                Some(assistant::MailEnv {
                    stores: &ctx.storage,
                    providers: &ctx.providers,
                }),
                SendMessage {
                    conversation_id: link.conversation_id,
                    text: text.to_string(),
                    tz: Some(link.tz.clone()),
                },
            )
            .await;
            let sent = match sent {
                Ok(s) => s,
                Err(Error::Conflict(_)) => return Ok(reply(t(lang, "no_ai"))),
                Err(Error::NotFound(_)) if link.conversation_id.is_some() => {
                    // The conversation was deleted in the app: start a new one.
                    sqlx::query("UPDATE channel_links SET conversation_id = NULL WHERE id = $1")
                        .bind(link.id)
                        .execute(db)
                        .await?;
                    return Box::pin(handle(
                        ctx,
                        Inbound {
                            content: Content::Text(text.to_string()),
                            ..msg
                        },
                    ))
                    .await;
                }
                Err(e) => {
                    tracing::warn!(error = %e, "assistant failed for a chat message");
                    return Ok(reply(t(lang, "error")));
                }
            };
            sqlx::query("UPDATE channel_links SET conversation_id = $2 WHERE id = $1")
                .bind(link.id)
                .bind(sent.conversation_id)
                .execute(db)
                .await?;
            let answer = sent
                .messages
                .iter()
                .rev()
                .find(|m| m.role == "assistant" && !m.text.trim().is_empty())
                .map(|m| m.text.clone())
                .unwrap_or_else(|| t(lang, "error").into());
            Ok(reply(&answer))
        }
        Content::File {
            filename,
            mime,
            bytes,
            caption,
        } => {
            let files = vec![Photo {
                filename,
                mime,
                bytes,
            }];
            receive_files(
                ctx,
                msg.channel,
                &msg.name,
                link.user_id,
                lang,
                files,
                &caption,
            )
            .await
        }
        Content::Album { photos, caption } => {
            let files = match album_scan(ctx, link.user_id, &photos).await? {
                Some(pdf) => vec![pdf],
                None => photos,
            };
            receive_files(
                ctx,
                msg.channel,
                &msg.name,
                link.user_id,
                lang,
                files,
                &caption,
            )
            .await
        }
    }
}

/// What to tell a member who can't use the assistant now.
async fn blocked(ctx: &ChannelCtx, user_id: Uuid) -> Result<Option<&'static str>> {
    use crate::ai::{self, Blocked, UsageKind};
    Ok(
        ai::blocked(&ctx.db, ctx.household_id, Some(user_id), UsageKind::Chat)
            .await?
            .map(|b| match b {
                Blocked::Off => "ai_off",
                _ => "limit",
            }),
    )
}

/// Put files from a chat in the sender's inbox, to be read; the adapter reports on each.
async fn receive_files(
    ctx: &ChannelCtx,
    channel: &str,
    name: &str,
    user_id: Uuid,
    lang: &'static str,
    files: Vec<Photo>,
    caption: &str,
) -> Result<Outcome> {
    let who = if name.is_empty() { channel } else { name };
    let channel_name = if channel == TELEGRAM {
        "Telegram"
    } else {
        "WhatsApp"
    };
    let note = if caption.trim().is_empty() {
        format!("{channel_name} · {who}")
    } else {
        format!("{channel_name} · {who}: {}", caption.trim())
    };
    let mut watch = Vec::with_capacity(files.len());
    for f in files {
        let item = inbox::receive(
            &ctx.db,
            &ctx.storage,
            ctx.household_id,
            user_id,
            Incoming {
                filename: f.filename,
                mime: f.mime,
                bytes: f.bytes,
                source: "agent".into(),
                note: note.clone(),
            },
        )
        .await?;
        watch.push(Watch {
            item_id: item.id,
            lang,
        });
    }
    Ok(Outcome {
        replies: vec![t(lang, "reading").into()],
        watch,
    })
}

/// An album of photos of pages becomes one scanned PDF, a page per photo, when Documents is on,
/// the sender scans their photos, and a page is found in every photo. `None` otherwise: the
/// photos go to the inbox one by one.
async fn album_scan(ctx: &ChannelCtx, user_id: Uuid, photos: &[Photo]) -> Result<Option<Photo>> {
    use crate::apps::{self, AppId};
    use crate::documents::settings;
    let images = photos
        .iter()
        .all(|p| p.mime.as_deref().is_some_and(|m| m.starts_with("image/")));
    if photos.len() < 2
        || !images
        || !apps::enabled(&ctx.db, ctx.household_id)
            .await?
            .contains(AppId::Documents)
    {
        return Ok(None);
    }
    let prefs = settings::preferences(&ctx.db, ctx.household_id, user_id).await?;
    if !prefs.auto_crop {
        return Ok(None);
    }
    let mode = match prefs.scan_mode {
        Some(m) => m,
        None => settings::get(&ctx.db, ctx.household_id).await?.scan_mode,
    };
    let pages: Vec<(Bytes, String)> = photos
        .iter()
        .map(|p| (p.bytes.clone(), p.mime.clone().unwrap_or_default()))
        .collect();
    let pdf = tokio::task::spawn_blocking(move || {
        let pages: Vec<(&[u8], &str)> = pages
            .iter()
            .map(|(b, m)| (b.as_ref(), m.as_str()))
            .collect();
        crate::documents::scans::photos_to_pdf(&pages, mode)
    })
    .await
    .map_err(Error::internal)?;
    Ok(pdf.map(|pdf| Photo {
        filename: format!("Scan {}.pdf", Utc::now().format("%Y-%m-%d %H.%M")),
        mime: Some("application/pdf".into()),
        bytes: Bytes::from(pdf),
    }))
}

impl Outcome {
    /// Unlinked chats don't have a language yet: add the French line too.
    fn with_fr_hint(mut self) -> Self {
        if let Some(first) = self.replies.first_mut() {
            *first = format!("{first}\n\n{}", t("fr", "not_linked"));
        }
        self
    }
}

/// `/start 123456`, `/link 123456`, `link 123456` or a bare `123456`.
fn link_code(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let code = match words.as_slice() {
        [c] => *c,
        [cmd, c]
            if matches!(
                cmd.to_lowercase().trim_start_matches('/'),
                "start" | "link" | "lier" | "relier"
            ) =>
        {
            *c
        }
        _ => return None,
    };
    (code.len() == 6 && code.chars().all(|c| c.is_ascii_digit())).then(|| code.to_string())
}

async fn link_chat(ctx: &ChannelCtx, msg: &Inbound, code: &str) -> Result<Outcome> {
    let row: Option<(Uuid, String, String, String, bool)> = sqlx::query_as(
        "DELETE FROM channel_link_codes
         WHERE household_id = $1 AND code_hash = $2
         RETURNING user_id, channel, lang, tz, expires_at > now()",
    )
    .bind(ctx.household_id)
    .bind(hash_token(code))
    .fetch_optional(&ctx.db)
    .await?;
    let Some((user_id, _, lang, tz, _)) = row.filter(|r| r.4 && r.1 == msg.channel) else {
        return Ok(Outcome {
            replies: vec![format!(
                "{}\n\n{}",
                t("en", "bad_code"),
                t("fr", "bad_code")
            )],
            watch: Vec::new(),
        });
    };
    if !crate::members::policy_of(&ctx.db, ctx.household_id, user_id)
        .await?
        .channels_allowed
    {
        return Ok(Outcome {
            replies: vec![t(lang_of(Some(&lang)), "channels_off").into()],
            watch: Vec::new(),
        });
    }
    sqlx::query(
        "INSERT INTO channel_links (id, household_id, user_id, channel, external_id, display_name, lang, tz, last_seen_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, now())
         ON CONFLICT (household_id, channel, external_id) DO UPDATE
         SET user_id = EXCLUDED.user_id, display_name = EXCLUDED.display_name, lang = EXCLUDED.lang,
             tz = EXCLUDED.tz, conversation_id = NULL, last_seen_at = now()",
    )
    .bind(new_id())
    .bind(ctx.household_id)
    .bind(user_id)
    .bind(msg.channel)
    .bind(&msg.external_id)
    .bind(&msg.name)
    .bind(&lang)
    .bind(&tz)
    .execute(&ctx.db)
    .await?;
    Ok(Outcome {
        replies: vec![t(lang_of(Some(&lang)), "linked").into()],
        watch: Vec::new(),
    })
}

// ---------------------------------------------------------------- inbox follow-up

fn kind_label(kind: &str, lang: &str) -> &'static str {
    let fr = lang == "fr";
    match kind {
        "invoice" if fr => "Facture",
        "invoice" => "Bill",
        "receipt" if fr => "Ticket",
        "receipt" => "Receipt",
        "contract" if fr => "Contrat",
        "contract" => "Contract",
        "letter" if fr => "Courrier",
        "letter" => "Letter",
        "photo" => "Photo",
        _ if fr => "Document",
        _ => "Document",
    }
}

/// One-message summary of what the inbox made of an item.
pub fn describe(item: &InboxItem, lang: &str) -> String {
    let fr = lang == "fr";
    match item.status.as_str() {
        "processing" => {
            if fr {
                "Je lis encore le document : il sera dans la boîte de réception de Homy.".into()
            } else {
                "Still reading it: it will be in Homy's inbox.".into()
            }
        }
        "failed" => {
            if fr {
                "Je n'ai pas pu lire ce fichier. Essayez une photo plus nette, bien à plat et éclairée.".into()
            } else {
                "I couldn't read this file. Try a sharper photo, flat and well lit.".into()
            }
        }
        status => {
            let mut parts = Vec::new();
            let kind = item
                .filed_as
                .as_deref()
                .filter(|k| *k != "document")
                .or(item.suggested_kind.as_deref())
                .unwrap_or("document");
            if let Some(e) = item.extraction.as_ref().map(|e| &e.0) {
                let m = &e.money;
                let what = if !m.payee.trim().is_empty() {
                    m.payee.trim()
                } else {
                    e.title.trim()
                };
                if !what.is_empty() {
                    parts.push(format!("**{}**", what));
                }
                if m.amount > 0.0 && !m.currency.trim().is_empty() {
                    let cur = m.currency.trim().to_uppercase();
                    parts.push(money::format_plain(money::from_major(m.amount, &cur), &cur));
                }
                if let Ok(d) = chrono::NaiveDate::parse_from_str(m.due_date.trim(), "%Y-%m-%d") {
                    parts.push(if fr {
                        format!("à payer d'ici le {}", d.format("%d.%m.%Y"))
                    } else {
                        format!("due {}", d.format("%-d %b %Y"))
                    });
                }
            }
            let head = format!("{}: {}", kind_label(kind, lang), parts.join(", "));
            let head = head.trim_end_matches(": ").to_string();
            let tail = match (status, fr) {
                ("filed", true) if kind == "photo" => "C'est dans les photos de Homy.",
                ("filed", false) if kind == "photo" => "Saved to Homy's photos.",
                ("filed", true) => "C'est classé dans Homy.",
                ("filed", false) => "Filed in Homy.",
                ("dismissed", true) => "Mis de côté.",
                ("dismissed", false) => "Dismissed.",
                (_, true) => {
                    "Ça attend une vérification rapide dans la boîte de réception de Homy."
                }
                (_, false) => "It's waiting for a quick check in Homy's inbox.",
            };
            format!("{head}\n{tail}")
        }
    }
}

/// Wait (up to `timeout`) for the inbox to read an item, then describe it.
pub async fn describe_when_done(
    db: &PgPool,
    household_id: Uuid,
    watch: &Watch,
    timeout: std::time::Duration,
) -> Result<String> {
    let start = std::time::Instant::now();
    loop {
        let item = inbox::get(
            db,
            &crate::spaces::Viewer::system(household_id),
            watch.item_id,
        )
        .await?;
        if item.status != "processing" || start.elapsed() >= timeout {
            return Ok(describe(&item, watch.lang));
        }
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
    }
}

// ---------------------------------------------------------------- formatting

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The assistant's light markdown (`**bold**`, `- ` lists) as Telegram HTML.
pub fn telegram_html(text: &str) -> String {
    text.lines()
        .map(|line| {
            let line = match line
                .trim_start()
                .strip_prefix("- ")
                .or_else(|| line.trim_start().strip_prefix("* "))
            {
                Some(rest) => format!("• {rest}"),
                None => line.trim_start_matches('#').trim_start().to_string(),
            };
            let mut out = String::new();
            for (i, part) in escape_html(&line).split("**").enumerate() {
                if i % 2 == 1 {
                    out.push_str(&format!("<b>{part}</b>"));
                } else {
                    out.push_str(part);
                }
            }
            // An unmatched ** leaves an odd number of parts: undo the last <b>.
            if line.matches("**").count() % 2 == 1 {
                return escape_html(&line);
            }
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The assistant's light markdown as WhatsApp text (`*bold*`).
pub fn whatsapp_text(text: &str) -> String {
    text.lines()
        .map(|line| {
            let line = line.trim_start_matches('#').trim_start();
            let line = match line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
                Some(rest) => format!("• {rest}"),
                None => line.to_string(),
            };
            line.replace("**", "*")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yes_or_no() {
        assert_eq!(confirmation("Oui !"), Some(true));
        assert_eq!(confirmation(" yes."), Some(true));
        assert_eq!(confirmation("non"), Some(false));
        assert_eq!(confirmation("Cancel"), Some(false));
        assert_eq!(confirmation("yes, and add milk"), None);
    }

    #[test]
    fn codes() {
        assert_eq!(link_code("/start 123456").as_deref(), Some("123456"));
        assert_eq!(link_code("link 012345").as_deref(), Some("012345"));
        assert_eq!(link_code("123456").as_deref(), Some("123456"));
        assert_eq!(link_code("Relier 654321").as_deref(), Some("654321"));
        assert_eq!(link_code("pay 123456"), None);
        assert_eq!(link_code("/start 12345"), None);
        assert_eq!(link_code("add 2 milk"), None);
    }

    #[test]
    fn describes_items() {
        let e = inbox::Extraction {
            kind: "invoice".into(),
            title: "Swisscom décembre".into(),
            money: inbox::Money {
                payee: "Swisscom".into(),
                amount: 84.5,
                currency: "chf".into(),
                due_date: "2026-12-31".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        let item = InboxItem {
            id: Uuid::nil(),
            status: "review".into(),
            source: "agent".into(),
            note: String::new(),
            filename: "x.jpg".into(),
            mime: "image/jpeg".into(),
            size_bytes: 1,
            extraction: Some(sqlx::types::Json(e)),
            confidence: Some(0.8),
            score: 80,
            missing: vec![],
            edits: None,
            accepted_by_homy: false,
            suggested_kind: Some("invoice".into()),
            error: None,
            filed_as: None,
            filed_id: None,
            space_id: Uuid::nil(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let photo = InboxItem {
            status: "filed".into(),
            filed_as: Some("photo".into()),
            suggested_kind: Some("photo".into()),
            extraction: Some(sqlx::types::Json(crate::inbox::Extraction {
                title: "Beach day".into(),
                ..Default::default()
            })),
            ..item.clone()
        };
        assert_eq!(
            describe(&photo, "en"),
            "Photo: **Beach day**\nSaved to Homy's photos."
        );
        let fr = describe(&item, "fr");
        assert!(fr.starts_with("Facture: **Swisscom**, "), "{fr}");
        assert!(
            fr.contains("84.50") && fr.contains("31.12.2026") && fr.contains("vérification"),
            "{fr}"
        );
        let en = describe(
            &InboxItem {
                status: "filed".into(),
                ..item
            },
            "en",
        );
        assert!(
            en.starts_with("Bill: **Swisscom**")
                && en.contains("due 31 Dec 2026")
                && en.ends_with("Filed in Homy."),
            "{en}"
        );
    }

    #[test]
    fn formats() {
        assert_eq!(
            telegram_html("Bills:\n- **Assura** CHF 412.60 <soon>\n## Next"),
            "Bills:\n• <b>Assura</b> CHF 412.60 &lt;soon&gt;\nNext"
        );
        assert_eq!(telegram_html("2 ** 3"), "2 ** 3");
        assert_eq!(whatsapp_text("- **Assura** due"), "• *Assura* due");
    }
}
