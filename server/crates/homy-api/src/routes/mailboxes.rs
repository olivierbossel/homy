//! The email addresses Homy reads for a member. An address is added, checked and removed
//! through its connected account (`routes/connections.rs`); here a member reads what each
//! address picks up and changes its monitors, folder or pause.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
};
use homy_core::{
    Result,
    mailboxes::{self, MailFolder, Mailbox, MailboxMessage, Mailboxes, UpdateMailbox},
};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_mailboxes))
        .routes(routes!(update_mailbox))
        .routes(routes!(mailbox_folders))
        .routes(routes!(mailbox_messages))
}

/// My email addresses and the kinds I can monitor.
#[utoipa::path(get, path = "/mailboxes", tag = "mailboxes",
    responses((status = 200, body = Mailboxes)))]
async fn list_mailboxes(State(s): State<AppState>, a: Auth) -> Result<Json<Mailboxes>> {
    Ok(Json(mailboxes::list(&s.db, &a).await?))
}

/// Change what an address monitors, its folder or password, or pause it.
#[utoipa::path(patch, path = "/mailboxes/{id}", tag = "mailboxes", request_body = UpdateMailbox,
    responses((status = 200, body = Mailbox), (status = 404)))]
async fn update_mailbox(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateMailbox>,
) -> Result<Json<Mailbox>> {
    Ok(Json(
        mailboxes::update(
            &s.db,
            &s.config.calendar_providers,
            &s.storage,
            &a,
            id,
            input,
        )
        .await?,
    ))
}

/// The folders of an address, asked from its mail server.
#[utoipa::path(get, path = "/mailboxes/{id}/folders", tag = "mailboxes",
    responses((status = 200, body = Vec<MailFolder>), (status = 400), (status = 404)))]
async fn mailbox_folders(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<MailFolder>>> {
    Ok(Json(
        mailboxes::list_folders(&s.db, &s.config.calendar_providers, &s.storage, &a, id).await?,
    ))
}

/// The last 50 messages picked up from an address.
#[utoipa::path(get, path = "/mailboxes/{id}/messages", tag = "mailboxes",
    responses((status = 200, body = Vec<MailboxMessage>), (status = 404)))]
async fn mailbox_messages(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<MailboxMessage>>> {
    Ok(Json(mailboxes::messages(&s.db, &a, id).await?))
}

/// Queue a check of each address that is due, every minute, for as long as the server runs.
pub fn schedule(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            homy_logs::new_trace(&state.logs, async {
                match mailboxes::queue_due(&state.db).await {
                    Ok(0) => {}
                    Ok(n) => tracing::debug!(queued = n, "mail checks queued"),
                    Err(e) => tracing::warn!("mail checks: {e}"),
                }
            })
            .await;
        }
    })
}
