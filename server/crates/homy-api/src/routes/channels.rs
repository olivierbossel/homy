//! Telegram and WhatsApp channels: setup, linking chats, and the WhatsApp webhook.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use homy_core::{
    Result,
    channels::{
        self, ChannelCtx, ChannelLink, ChannelStatus, LinkCode, NewLinkCode, TelegramSetup,
        WhatsappPair, WhatsappSetup, bridge, bridge::WhatsappPairing, telegram, whatsapp,
    },
    households::Role,
};
use serde::Deserialize;
use std::{collections::HashMap, time::Duration};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(channel_status))
        .routes(routes!(set_telegram, remove_telegram))
        .routes(routes!(set_whatsapp, remove_whatsapp))
        .routes(routes!(pair_whatsapp, whatsapp_pairing))
        .routes(routes!(create_link_code))
        .routes(routes!(list_channel_links))
        .routes(routes!(delete_channel_link))
}

pub fn ctx(s: &AppState, household_id: Uuid) -> ChannelCtx {
    ChannelCtx {
        db: s.db.clone(),
        storage: s.storage.clone(),
        ai: s.config.ai.clone(),
        models: s.models.clone(),
        apis: s.config.channels.clone(),
        providers: s.config.calendar_providers.clone(),
        household_id,
    }
}

/// Which channels are connected. The WhatsApp verify token is only shown to admins.
#[utoipa::path(get, path = "/channels", tag = "channels",
    responses((status = 200, body = ChannelStatus)))]
async fn channel_status(State(s): State<AppState>, a: Auth) -> Result<Json<ChannelStatus>> {
    Ok(Json(
        channels::status(
            &s.db,
            &s.config.channels,
            a.household_id,
            a.require(Role::Admin).is_ok(),
        )
        .await?,
    ))
}

/// Connect a Telegram bot (admins). The token is checked with Telegram.
#[utoipa::path(put, path = "/channels/telegram", tag = "channels", request_body = TelegramSetup,
    responses((status = 200, body = ChannelStatus)))]
async fn set_telegram(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<TelegramSetup>,
) -> Result<Json<ChannelStatus>> {
    a.require(Role::Admin)?;
    Ok(Json(
        channels::set_telegram(&s.db, &s.config.channels, a.household_id, input).await?,
    ))
}

#[utoipa::path(delete, path = "/channels/telegram", tag = "channels", responses((status = 204)))]
async fn remove_telegram(State(s): State<AppState>, a: Auth) -> Result<StatusCode> {
    a.require(Role::Admin)?;
    channels::remove_telegram(&s.db, a.household_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Connect a WhatsApp Business number (admins).
#[utoipa::path(put, path = "/channels/whatsapp", tag = "channels", request_body = WhatsappSetup,
    responses((status = 200, body = ChannelStatus)))]
async fn set_whatsapp(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<WhatsappSetup>,
) -> Result<Json<ChannelStatus>> {
    a.require(Role::Admin)?;
    Ok(Json(
        channels::set_whatsapp(&s.db, &s.config.channels, a.household_id, input).await?,
    ))
}

#[utoipa::path(delete, path = "/channels/whatsapp", tag = "channels", responses((status = 204)))]
async fn remove_whatsapp(State(s): State<AppState>, a: Auth) -> Result<StatusCode> {
    a.require(Role::Admin)?;
    channels::remove_whatsapp(&s.db, &s.config.channels, a.household_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Link a spare phone as the household's WhatsApp, through the bridge (admins): answers a QR code
/// to scan, or a code to type when `phone` is given. 409 when the installation has no bridge.
#[utoipa::path(post, path = "/channels/whatsapp/pair", tag = "channels", request_body = WhatsappPair,
    responses((status = 200, body = WhatsappPairing)))]
async fn pair_whatsapp(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<WhatsappPair>,
) -> Result<Json<WhatsappPairing>> {
    a.require(Role::Admin)?;
    Ok(Json(
        channels::pair_whatsapp(&s.db, &s.config.channels, a.household_id, input).await?,
    ))
}

/// Where linking the spare phone stands (admins); poll it while the QR code is shown.
#[utoipa::path(get, path = "/channels/whatsapp/pair", tag = "channels",
    responses((status = 200, body = WhatsappPairing)))]
async fn whatsapp_pairing(State(s): State<AppState>, a: Auth) -> Result<Json<WhatsappPairing>> {
    a.require(Role::Admin)?;
    Ok(Json(
        channels::whatsapp_pairing(&s.db, &s.config.channels, a.household_id).await?,
    ))
}

/// A one-time code (15 minutes) to link a chat to the member.
#[utoipa::path(post, path = "/channels/link-codes", tag = "channels", request_body = NewLinkCode,
    responses((status = 201, body = LinkCode)))]
async fn create_link_code(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewLinkCode>,
) -> Result<(StatusCode, Json<LinkCode>)> {
    let code = channels::create_code(&s.db, a.household_id, a.user_id, input).await?;
    Ok((StatusCode::CREATED, Json(code)))
}

/// The member's linked chats.
#[utoipa::path(get, path = "/channels/links", tag = "channels",
    responses((status = 200, body = Vec<ChannelLink>)))]
async fn list_channel_links(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<ChannelLink>>> {
    Ok(Json(
        channels::links(&s.db, a.household_id, a.user_id).await?,
    ))
}

#[utoipa::path(delete, path = "/channels/links/{id}", tag = "channels", responses((status = 204)))]
async fn delete_channel_link(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    channels::delete_link(&s.db, a.household_id, a.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- WhatsApp webhook (no auth)

#[derive(Deserialize)]
pub struct Challenge {
    #[serde(rename = "hub.mode", default)]
    mode: String,
    #[serde(rename = "hub.verify_token", default)]
    token: String,
    #[serde(rename = "hub.challenge", default)]
    challenge: String,
}

/// Meta's subscription check.
pub async fn whatsapp_verify(
    State(s): State<AppState>,
    Path(household): Path<Uuid>,
    Query(q): Query<Challenge>,
) -> Response {
    match whatsapp::challenge(&ctx(&s, household), &q.mode, &q.token, &q.challenge).await {
        Ok(c) => c.into_response(),
        Err(_) => StatusCode::FORBIDDEN.into_response(),
    }
}

/// Incoming WhatsApp events: checked against the app secret, then handled in the background.
pub async fn whatsapp_event(
    State(s): State<AppState>,
    Path(household): Path<Uuid>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let c = ctx(&s, household);
    let sig = headers
        .get("x-hub-signature-256")
        .and_then(|v| v.to_str().ok());
    let wa = match whatsapp::authenticate(&c, &body, sig).await {
        Ok(wa) => wa,
        Err(e) => return e.into_response(),
    };
    let Ok(event) = serde_json::from_slice(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    homy_logs::spawn(whatsapp::process(c, wa, event, Duration::from_secs(45)));
    StatusCode::OK.into_response()
}

/// Messages the WhatsApp bridge forwards: signed with the shared secret, handled in the background.
pub async fn whatsapp_bridge_event(
    State(s): State<AppState>,
    Path(household): Path<Uuid>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let c = ctx(&s, household);
    let sig = headers
        .get("x-homy-signature")
        .and_then(|v| v.to_str().ok());
    let b = match bridge::authenticate(&c, &body, sig).await {
        Ok(b) => b,
        Err(e) => return e.into_response(),
    };
    let Ok(msg) = serde_json::from_slice(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    homy_logs::spawn(bridge::process(c, b, msg, Duration::from_secs(45)));
    StatusCode::OK.into_response()
}

// ---------------------------------------------------------------- Telegram pollers

/// Keep one Telegram poller per configured bot, restarting them when tokens change.
pub fn supervise(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut running: HashMap<Uuid, (String, tokio::task::JoinHandle<()>)> = HashMap::new();
        loop {
            let bots: Vec<(Uuid, String)> = sqlx::query_as(
                "SELECT household_id, telegram_token FROM channel_settings WHERE telegram_token IS NOT NULL",
            )
            .fetch_all(&state.db)
            .await
            .unwrap_or_default();
            running.retain(|hid, (token, task)| {
                let keep = bots.iter().any(|(h, t)| h == hid && t == token) && !task.is_finished();
                if !keep {
                    task.abort();
                }
                keep
            });
            for (hid, token) in bots {
                running.entry(hid).or_insert_with(|| {
                    let run = telegram::run(ctx(&state, hid), token.clone());
                    let logs = state.logs.clone();
                    let task = tokio::spawn(async move { homy_logs::new_trace(&logs, run).await });
                    (token, task)
                });
            }
            tokio::time::sleep(Duration::from_secs(10)).await;
        }
    })
}
