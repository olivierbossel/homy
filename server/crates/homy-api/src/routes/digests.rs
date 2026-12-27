//! The member's digest: settings, preview and "send me one now".

use crate::{extract::Auth, state::AppState};
use axum::{Json, extract::State};
use homy_core::{
    Result,
    digests::{self, DigestPreview, DigestSent, DigestSettings, SetDigest},
};
use utoipa_axum::{router::OpenApiRouter, routes};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(my_digest, set_my_digest))
        .routes(routes!(preview_my_digest))
        .routes(routes!(send_my_digest))
}

/// My digest in this household.
#[utoipa::path(get, path = "/me/digest", tag = "digests",
    responses((status = 200, body = DigestSettings)))]
async fn my_digest(State(s): State<AppState>, a: Auth) -> Result<Json<DigestSettings>> {
    Ok(Json(
        digests::settings(&s.db, a.household_id, a.user_id).await?,
    ))
}

/// Turn my digest on (needs a linked chat) or off, and choose when it comes.
#[utoipa::path(put, path = "/me/digest", tag = "digests", request_body = SetDigest,
    responses((status = 200, body = DigestSettings), (status = 403), (status = 409)))]
async fn set_my_digest(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<SetDigest>,
) -> Result<Json<DigestSettings>> {
    Ok(Json(
        digests::set(&s.db, a.household_id, a.user_id, input).await?,
    ))
}

/// What my digest would say today.
#[utoipa::path(get, path = "/me/digest/preview", tag = "digests",
    responses((status = 200, body = DigestPreview)))]
async fn preview_my_digest(State(s): State<AppState>, a: Auth) -> Result<Json<DigestPreview>> {
    Ok(Json(
        digests::preview(&s.db, a.household_id, a.user_id).await?,
    ))
}

/// Send today's digest to my linked chats now.
#[utoipa::path(post, path = "/me/digest/send", tag = "digests",
    responses((status = 200, body = DigestSent), (status = 403), (status = 409)))]
async fn send_my_digest(State(s): State<AppState>, a: Auth) -> Result<Json<DigestSent>> {
    Ok(Json(
        digests::send_now(&s.db, &s.config.channels, a.household_id, a.user_id).await?,
    ))
}

/// Check for due digests every 5 minutes, for as long as the server runs.
pub fn schedule(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(300));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            homy_logs::new_trace(&state.logs, async {
                match digests::run_due(&state.db, &state.config.channels, chrono::Utc::now()).await
                {
                    Ok(0) => {}
                    Ok(n) => tracing::info!(sent = n, "digests sent"),
                    Err(e) => tracing::warn!("digests: {e}"),
                }
            })
            .await;
        }
    })
}
