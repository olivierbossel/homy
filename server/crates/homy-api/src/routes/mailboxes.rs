//! A member's email addresses that Homy reads, Google / Microsoft sign-in, and the
//! installation's OAuth clients.

use crate::{
    extract::{AdminAuth, Auth},
    state::AppState,
};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::Html,
};
use homy_core::{
    Result,
    mailboxes::{
        self, Mailbox, MailboxMessage, Mailboxes, NewMailbox, UpdateMailbox,
        oauth::{self, MailSignIn, Provider, SetOAuthClient, SignInUrl, StartSignIn},
    },
};
use serde::Deserialize;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_mailboxes, create_mailbox))
        .routes(routes!(update_mailbox, delete_mailbox))
        .routes(routes!(check_mailbox))
        .routes(routes!(mailbox_messages))
        .routes(routes!(start_mailbox_sign_in))
        .routes(routes!(mail_sign_in))
        .routes(routes!(set_mail_sign_in, remove_mail_sign_in))
}

/// Where Google and Microsoft send the member back: `HOMY_PUBLIC_URL`, else this request's origin.
fn redirect_uri(s: &AppState, headers: &HeaderMap) -> String {
    let base = s.config.public_url.clone().unwrap_or_else(|| {
        let get = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
        let proto = get("x-forwarded-proto").unwrap_or("http");
        let host = get("x-forwarded-host")
            .or_else(|| get(header::HOST.as_str()))
            .unwrap_or("localhost:8787");
        format!("{proto}://{host}")
    });
    format!(
        "{}/api/mailboxes/oauth/callback",
        base.trim_end_matches('/')
    )
}

/// My email addresses, the kinds I can monitor and the sign-in providers.
#[utoipa::path(get, path = "/mailboxes", tag = "mailboxes",
    responses((status = 200, body = Mailboxes)))]
async fn list_mailboxes(State(s): State<AppState>, a: Auth) -> Result<Json<Mailboxes>> {
    Ok(Json(mailboxes::list(&s.db, &a).await?))
}

/// Connect an address over IMAP; the connection is tested first.
#[utoipa::path(post, path = "/mailboxes", tag = "mailboxes", request_body = NewMailbox,
    responses((status = 201, body = Mailbox), (status = 400), (status = 403), (status = 409)))]
async fn create_mailbox(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewMailbox>,
) -> Result<(StatusCode, Json<Mailbox>)> {
    let m = mailboxes::create(&s.db, &s.storage, &a, input).await?;
    Ok((StatusCode::CREATED, Json(m)))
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
        mailboxes::update(&s.db, &s.storage, &a, id, input).await?,
    ))
}

#[utoipa::path(delete, path = "/mailboxes/{id}", tag = "mailboxes",
    responses((status = 204), (status = 404)))]
async fn delete_mailbox(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    mailboxes::delete(&s.db, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Check an address now.
#[utoipa::path(post, path = "/mailboxes/{id}/check", tag = "mailboxes",
    responses((status = 202), (status = 404), (status = 409)))]
async fn check_mailbox(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    mailboxes::check_now(&s.db, &a, id).await?;
    Ok(StatusCode::ACCEPTED)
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

/// Start "Sign in with Google / Microsoft"; open the returned page.
#[utoipa::path(post, path = "/mailboxes/oauth/{provider}", tag = "mailboxes", request_body = StartSignIn,
    params(("provider" = Provider, Path)),
    responses((status = 200, body = SignInUrl), (status = 409)))]
async fn start_mailbox_sign_in(
    State(s): State<AppState>,
    a: Auth,
    Path(provider): Path<String>,
    headers: HeaderMap,
    Json(input): Json<StartSignIn>,
) -> Result<Json<SignInUrl>> {
    let provider = Provider::parse(&provider)?;
    let uri = redirect_uri(&s, &headers);
    Ok(Json(
        oauth::start(&s.db, s.storage.key(), &a, provider, &uri, input).await?,
    ))
}

#[derive(Deserialize)]
pub struct Callback {
    #[serde(default)]
    code: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    error_description: Option<String>,
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn page(title: &str, text: &str) -> Html<String> {
    Html(format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" \
         content=\"width=device-width\"><title>Homy</title><style>body{{font:16px system-ui;\
         max-width:28rem;margin:4rem auto;padding:0 1rem;line-height:1.5}}</style></head><body>\
         <h1>{}</h1><p>{}</p></body></html>",
        escape(title),
        escape(text)
    ))
}

/// Google and Microsoft send the member back here (no session: the state identifies them).
pub async fn mailbox_sign_in_callback(
    State(s): State<AppState>,
    Query(q): Query<Callback>,
) -> (StatusCode, Html<String>) {
    if let Some(e) = q.error {
        let _ = sqlx::query("DELETE FROM mailbox_oauth_pending WHERE state = $1")
            .bind(&q.state)
            .execute(&s.db)
            .await;
        return (
            StatusCode::BAD_REQUEST,
            page("Not connected", &q.error_description.unwrap_or(e)),
        );
    }
    match oauth::complete(&s.db, s.storage.key(), &q.state, &q.code).await {
        Ok(address) => (
            StatusCode::OK,
            page(
                "Connected",
                &format!(
                    "{address} is connected to Homy. You can close this window and go back to Homy."
                ),
            ),
        ),
        Err(e) => (e.status(), page("Not connected", &e.to_string())),
    }
}

/// The installation's Google and Microsoft clients for email sign-in (admins).
#[utoipa::path(get, path = "/instance/mail-sign-in", tag = "instance",
    responses((status = 200, body = MailSignIn), (status = 403)))]
async fn mail_sign_in(
    State(s): State<AppState>,
    a: AdminAuth,
    headers: HeaderMap,
) -> Result<Json<MailSignIn>> {
    let uri = redirect_uri(&s, &headers);
    Ok(Json(
        oauth::sign_in_settings(&s.db, a.0.user_id, uri).await?,
    ))
}

#[utoipa::path(put, path = "/instance/mail-sign-in/{provider}", tag = "instance",
    request_body = SetOAuthClient, params(("provider" = Provider, Path)),
    responses((status = 204), (status = 400), (status = 403)))]
async fn set_mail_sign_in(
    State(s): State<AppState>,
    a: AdminAuth,
    Path(provider): Path<String>,
    Json(input): Json<SetOAuthClient>,
) -> Result<StatusCode> {
    let provider = Provider::parse(&provider)?;
    oauth::set_client(&s.db, s.storage.key(), a.0.user_id, provider, input).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/instance/mail-sign-in/{provider}", tag = "instance",
    params(("provider" = Provider, Path)), responses((status = 204), (status = 403)))]
async fn remove_mail_sign_in(
    State(s): State<AppState>,
    a: AdminAuth,
    Path(provider): Path<String>,
) -> Result<StatusCode> {
    let provider = Provider::parse(&provider)?;
    oauth::remove_client(&s.db, a.0.user_id, provider).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Queue a check of each address that is due, every minute, for as long as the server runs.
pub fn schedule(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            match mailboxes::queue_due(&state.db).await {
                Ok(0) => {}
                Ok(n) => tracing::debug!(queued = n, "mail checks queued"),
                Err(e) => tracing::warn!("mail checks: {e}"),
            }
        }
    })
}
