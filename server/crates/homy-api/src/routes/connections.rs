//! Connected accounts: what a member can connect, their accounts, the sign-in flows, and the
//! installation's choices (admins).

use crate::{
    extract::{AdminAuth, Auth},
    state::AppState,
};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
};
use homy_core::{
    Error, Result,
    connections::{
        self, Connection, NewConnection, OfferedProvider, UpdateConnection,
        admin::{self, ConnectionSettings, SetOAuthClient, SetProvider},
        nextcloud::{self, NextcloudLogin, StartNextcloud},
        outbox::{self, PendingMail},
        sign_in::{self, SignInUrl, StartSignIn},
    },
    contacts::{
        books::AddressBook,
        remote::{self, AddRemoteAddressBook, RemoteAddressBook},
    },
};
use serde::Deserialize;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_connections, create_connection))
        .routes(routes!(connection_providers))
        .routes(routes!(
            get_connection,
            update_connection,
            delete_connection
        ))
        .routes(routes!(check_connection))
        .routes(routes!(list_outbox))
        .routes(routes!(send_outbox_mail))
        .routes(routes!(cancel_outbox_mail))
        .routes(routes!(
            connection_address_books,
            add_connection_address_book
        ))
        .routes(routes!(start_connection_sign_in))
        .routes(routes!(start_nextcloud))
        .routes(routes!(poll_nextcloud))
        .routes(routes!(connection_settings))
        .routes(routes!(set_connection_provider))
        .routes(routes!(set_oauth_client, remove_oauth_client))
}

/// This server's address as the browser sees it: `HOMY_PUBLIC_URL`, else the request's origin.
pub fn server_base(s: &AppState, headers: &HeaderMap) -> String {
    let base = s.public_url().unwrap_or_else(|| {
        let get = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
        let proto = get("x-forwarded-proto").unwrap_or("http");
        let host = get("x-forwarded-host")
            .or_else(|| get(header::HOST.as_str()))
            .unwrap_or("localhost:8787");
        format!("{proto}://{host}")
    });
    base.trim_end_matches('/').to_string()
}

fn callback_uri(s: &AppState, headers: &HeaderMap) -> String {
    format!("{}/api/connections/oauth/callback", server_base(s, headers))
}

/// My connected accounts.
#[utoipa::path(get, path = "/connections", tag = "connections",
    responses((status = 200, body = Vec<Connection>)))]
async fn list_connections(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Connection>>> {
    Ok(Json(connections::list(&s.db, &a).await?))
}

/// What I can connect, and for which services.
#[utoipa::path(get, path = "/connections/providers", tag = "connections",
    responses((status = 200, body = Vec<OfferedProvider>)))]
async fn connection_providers(
    State(s): State<AppState>,
    a: Auth,
) -> Result<Json<Vec<OfferedProvider>>> {
    Ok(Json(
        connections::offered(&s.db, &s.config.calendar_providers, &a).await?,
    ))
}

/// Connect an account with a password (a preset or any server). Each service is tested first.
#[utoipa::path(post, path = "/connections", tag = "connections", request_body = NewConnection,
    responses((status = 201, body = Connection), (status = 400), (status = 403), (status = 409)))]
async fn create_connection(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewConnection>,
) -> Result<(StatusCode, Json<Connection>)> {
    let c = connections::connect(
        &s.db,
        &s.config.calendar_providers,
        s.storage.key(),
        &a,
        input,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(c)))
}

/// One of my connected accounts.
#[utoipa::path(get, path = "/connections/{id}", tag = "connections",
    responses((status = 200, body = Connection), (status = 404)))]
async fn get_connection(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Connection>> {
    Ok(Json(connections::get(&s.db, &a, id).await?))
}

/// Change an account's services, assistant access, password or servers.
#[utoipa::path(patch, path = "/connections/{id}", tag = "connections",
    request_body = UpdateConnection,
    responses((status = 200, body = Connection), (status = 404), (status = 409)))]
async fn update_connection(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateConnection>,
) -> Result<Json<Connection>> {
    Ok(Json(
        connections::update(
            &s.db,
            &s.config.calendar_providers,
            s.storage.key(),
            &a,
            id,
            input,
        )
        .await?,
    ))
}

/// Disconnect an account: its services leave Homy; nothing changes on the provider.
#[utoipa::path(delete, path = "/connections/{id}", tag = "connections",
    responses((status = 204), (status = 404)))]
async fn delete_connection(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    connections::delete(&s.db, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Read the account's mail and sync its calendars now.
#[utoipa::path(post, path = "/connections/{id}/check", tag = "connections",
    responses((status = 200, body = Connection), (status = 404)))]
async fn check_connection(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Connection>> {
    Ok(Json(
        connections::check_now(&s.db, &s.config.calendar_providers, s.storage.key(), &a, id)
            .await?,
    ))
}

/// The messages the assistant prepared for me to send, waiting for my confirmation.
#[utoipa::path(get, path = "/mail/outbox", tag = "connections",
    responses((status = 200, body = Vec<PendingMail>)))]
async fn list_outbox(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<PendingMail>>> {
    Ok(Json(outbox::list(&s.db, &a).await?))
}

/// Send a message the assistant prepared. 409 once it expired or was already sent or cancelled.
#[utoipa::path(post, path = "/mail/outbox/{id}/send", tag = "connections",
    responses((status = 200, body = PendingMail), (status = 404), (status = 409)))]
async fn send_outbox_mail(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<PendingMail>> {
    Ok(Json(
        outbox::send(
            &s.db,
            &s.config.calendar_providers,
            s.storage.key(),
            a.household_id,
            a.user_id,
            id,
        )
        .await?,
    ))
}

/// Cancel a message the assistant prepared.
#[utoipa::path(post, path = "/mail/outbox/{id}/cancel", tag = "connections",
    responses((status = 204), (status = 404), (status = 409)))]
async fn cancel_outbox_mail(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    outbox::cancel(&s.db, a.household_id, a.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The address books of one of my accounts with contacts on, and which are in Homy.
#[utoipa::path(get, path = "/connections/{id}/address-books", tag = "connections",
    responses((status = 200, body = Vec<RemoteAddressBook>), (status = 404)))]
async fn connection_address_books(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<RemoteAddressBook>>> {
    Ok(Json(
        remote::remote_books(&s.db, &s.config.calendar_providers, s.storage.key(), &a, id).await?,
    ))
}

/// Add one of the account's address books to Homy; it syncs both ways from then on.
#[utoipa::path(post, path = "/connections/{id}/address-books", tag = "connections",
    request_body = AddRemoteAddressBook,
    responses((status = 201, body = AddressBook), (status = 404), (status = 409)))]
async fn add_connection_address_book(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<AddRemoteAddressBook>,
) -> Result<(StatusCode, Json<AddressBook>)> {
    let book = remote::add_book(
        &s.db,
        &s.config.calendar_providers,
        s.storage.key(),
        &a,
        id,
        input,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(book)))
}

/// Queue the sync of external address books that are due, every minute.
pub fn schedule_contacts_sync(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            homy_logs::new_trace(&state.logs, async {
                if let Err(e) = remote::queue_due(&state.db).await {
                    tracing::warn!("external address book sync: {e}");
                }
            })
            .await;
        }
    })
}

/// Start signing in with Google (`google`) or Microsoft (`microsoft`).
#[utoipa::path(post, path = "/connections/oauth/{provider}", tag = "connections",
    request_body = StartSignIn,
    responses((status = 200, body = SignInUrl), (status = 400), (status = 409)))]
async fn start_connection_sign_in(
    State(s): State<AppState>,
    a: Auth,
    Path(provider): Path<String>,
    headers: HeaderMap,
    Json(input): Json<StartSignIn>,
) -> Result<Json<SignInUrl>> {
    let uri = callback_uri(&s, &headers);
    Ok(Json(
        sign_in::start(
            &s.db,
            &s.config.calendar_providers,
            s.storage.key(),
            &a,
            &provider,
            "connections",
            &uri,
            input,
        )
        .await?,
    ))
}

/// Start Nextcloud's login flow: open `login_url`, then ask about `flow` until it answers.
#[utoipa::path(post, path = "/connections/nextcloud", tag = "connections",
    request_body = StartNextcloud,
    responses((status = 200, body = NextcloudLogin), (status = 400), (status = 409)))]
async fn start_nextcloud(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<StartNextcloud>,
) -> Result<Json<NextcloudLogin>> {
    Ok(Json(
        nextcloud::start(&s.db, &s.config.calendar_providers, &a, input).await?,
    ))
}

/// Whether the member approved Homy on their Nextcloud: 202 while not yet.
#[utoipa::path(post, path = "/connections/nextcloud/{flow}", tag = "connections",
    responses((status = 201, body = Connection), (status = 202), (status = 404)))]
async fn poll_nextcloud(
    State(s): State<AppState>,
    a: Auth,
    Path(flow): Path<String>,
) -> Result<Response> {
    Ok(
        match nextcloud::poll(
            &s.db,
            &s.config.calendar_providers,
            s.storage.key(),
            &a,
            &flow,
        )
        .await?
        {
            Some(c) => (StatusCode::CREATED, Json(c)).into_response(),
            None => StatusCode::ACCEPTED.into_response(),
        },
    )
}

#[derive(Deserialize)]
pub struct Callback {
    #[serde(default)]
    code: Option<String>,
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

/// Google and Microsoft send the browser back here (no session: the state says who it is).
/// Also answers the address Settings → Email registered before connected accounts.
pub async fn sign_in_callback(State(s): State<AppState>, Query(q): Query<Callback>) -> Response {
    let error = q
        .error
        .as_deref()
        .map(|e| q.error_description.clone().unwrap_or_else(|| e.to_string()));
    let finished = sign_in::finish(
        &s.db,
        &s.config.calendar_providers,
        s.storage.key(),
        &q.state,
        q.code.as_deref(),
        error.as_deref(),
    )
    .await;
    let f = match finished {
        Ok(f) => f,
        Err(e) => {
            let msg = match e {
                Error::NotFound(_) => "this sign-in has expired: start again from Homy".into(),
                e => e.to_string(),
            };
            return (StatusCode::BAD_REQUEST, page("Not connected", &msg)).into_response();
        }
    };
    let (param, id) = match f.origin.as_str() {
        "calendar" => (
            "calendarAccount",
            f.outcome.as_ref().ok().and_then(|d| d.calendar_account_id),
        ),
        _ => ("connection", None),
    };
    if let Some(to) = f.back(param, id) {
        return Redirect::to(&to).into_response();
    }
    match &f.outcome {
        Ok(d) => (
            StatusCode::OK,
            page(
                "Connected",
                &format!(
                    "{} is connected to Homy. You can close this window and go back to Homy.",
                    d.account
                ),
            ),
        )
            .into_response(),
        Err(e) => (e.status(), page("Not connected", &e.to_string())).into_response(),
    }
}

/// The providers members may connect, and the Google and Microsoft clients (admins).
#[utoipa::path(get, path = "/instance/connections", tag = "instance",
    responses((status = 200, body = ConnectionSettings), (status = 403)))]
async fn connection_settings(
    State(s): State<AppState>,
    a: AdminAuth,
    headers: HeaderMap,
) -> Result<Json<ConnectionSettings>> {
    let uri = callback_uri(&s, &headers);
    Ok(Json(
        admin::settings(&s.db, &s.config.calendar_providers, a.0.user_id, uri).await?,
    ))
}

/// Turn a provider on or off, and choose its services.
#[utoipa::path(put, path = "/instance/connections/{provider}", tag = "instance",
    request_body = SetProvider, responses((status = 204), (status = 400), (status = 403)))]
async fn set_connection_provider(
    State(s): State<AppState>,
    a: AdminAuth,
    Path(provider): Path<String>,
    Json(input): Json<SetProvider>,
) -> Result<StatusCode> {
    admin::set_provider(&s.db, a.0.user_id, &provider, input).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Register the OAuth client of Google or Microsoft.
#[utoipa::path(put, path = "/instance/connections/{provider}/client", tag = "instance",
    request_body = SetOAuthClient, responses((status = 204), (status = 400), (status = 403)))]
async fn set_oauth_client(
    State(s): State<AppState>,
    a: AdminAuth,
    Path(provider): Path<String>,
    Json(input): Json<SetOAuthClient>,
) -> Result<StatusCode> {
    admin::set_client(&s.db, s.storage.key(), a.0.user_id, &provider, input).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/instance/connections/{provider}/client", tag = "instance",
    responses((status = 204), (status = 403)))]
async fn remove_oauth_client(
    State(s): State<AppState>,
    a: AdminAuth,
    Path(provider): Path<String>,
) -> Result<StatusCode> {
    admin::remove_client(&s.db, a.0.user_id, &provider).await?;
    Ok(StatusCode::NO_CONTENT)
}
