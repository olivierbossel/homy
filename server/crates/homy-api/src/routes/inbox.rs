use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::StatusCode,
    response::Response,
};
use homy_core::{
    Result,
    auth::AuthVia,
    calendar::scheduling::Answer,
    inbox::{
        self, FileRequest, InboxItem, InboxPage, InboxQuery, InboxSettings, Incoming,
        feed::{self, InboxFeed},
        invitations::{self, Answered, CancelledAnswer},
        notices::{self, ReadNotices},
    },
};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    let upload = OpenApiRouter::new()
        .routes(routes!(receive))
        .layer(DefaultBodyLimit::disable());
    OpenApiRouter::new()
        .merge(upload)
        .routes(routes!(list_inbox))
        .routes(routes!(feed_inbox))
        .routes(routes!(answer_mail_invitation))
        .routes(routes!(answer_cancelled_invitation))
        .routes(routes!(read_inbox_notices))
        .routes(routes!(get_inbox_settings, set_inbox_settings))
        .routes(routes!(get_item, edit_inbox_item, delete_item))
        .routes(routes!(item_file))
        .routes(routes!(file_item))
        .routes(routes!(dismiss_item))
        .routes(routes!(retry_item))
        .layer(tower_http::add_extension::AddExtensionLayer::new(
            crate::extract::NoGuests,
        ))
}

#[derive(ToSchema)]
#[allow(dead_code)]
struct InboxForm {
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
    /// `app`, `agent` or `email`; defaults to `agent` for API tokens, `app` otherwise.
    source: Option<String>,
    /// Free text sent with the file (e.g. the chat message).
    note: Option<String>,
}

/// Send a file to the inbox; it is read and classified in the background.
#[utoipa::path(post, path = "/inbox", tag = "inbox",
    request_body(content = InboxForm, content_type = "multipart/form-data"),
    responses((status = 201, body = InboxItem)))]
async fn receive(
    State(s): State<AppState>,
    a: Auth,
    form: Multipart,
) -> Result<(StatusCode, Json<InboxItem>)> {
    let up = super::upload::read(form, s.config.max_upload_bytes).await?;
    let default_source = match a.via {
        AuthVia::ApiToken(_) | AuthVia::Agent(_) | AuthVia::App(_) | AuthVia::Internal => "agent",
        AuthVia::Session(_) => "app",
    };
    let input = Incoming {
        source: up.field("source").unwrap_or_else(|| default_source.into()),
        note: up.field("note").unwrap_or_default(),
        filename: up.filename,
        mime: up.mime,
        bytes: up.bytes,
    };
    let item = inbox::receive(&s.db, &s.storage, a.household_id, a.user_id, input).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

#[utoipa::path(get, path = "/inbox", tag = "inbox", params(InboxQuery),
    responses((status = 200, body = InboxPage)))]
async fn list_inbox(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<InboxQuery>,
) -> Result<Json<InboxPage>> {
    Ok(Json(inbox::list(&s.db, &a.viewer(), q).await?))
}

/// Everything that waits for the member: documents to accept, invitations, what children
/// ask, visitors' photos and Homy's suggestions.
#[utoipa::path(get, path = "/inbox/feed", tag = "inbox",
    responses((status = 200, body = InboxFeed)))]
async fn feed_inbox(State(s): State<AppState>, a: Auth) -> Result<Json<InboxFeed>> {
    Ok(Json(feed::list(&s.db, &a).await?))
}

/// Answer an invitation that came by email: its event joins my calendar, unless I decline. The answer
/// says whether the organizer was told.
#[utoipa::path(post, path = "/inbox/invitations/{id}/answer", tag = "inbox", request_body = Answer,
    responses((status = 200, body = Answered)))]
async fn answer_mail_invitation(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<Answer>,
) -> Result<Json<Answered>> {
    Ok(Json(
        invitations::answer(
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

/// An event I had added was cancelled by its organizer: take it out of my calendar, or keep it.
#[utoipa::path(post, path = "/inbox/invitations/{id}/cancelled", tag = "inbox",
    request_body = CancelledAnswer, responses((status = 204)))]
async fn answer_cancelled_invitation(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<CancelledAnswer>,
) -> Result<StatusCode> {
    invitations::answer_cancelled(&s.db, &a, id, input).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// "Got it": these notices leave my Inbox.
#[utoipa::path(post, path = "/inbox/notices/read", tag = "inbox", request_body = ReadNotices,
    responses((status = 204)))]
async fn read_inbox_notices(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<ReadNotices>,
) -> Result<StatusCode> {
    notices::done(&s.db, &a, &input.ids).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// My choices for my Inbox.
#[utoipa::path(get, path = "/inbox/settings", tag = "inbox",
    responses((status = 200, body = InboxSettings)))]
async fn get_inbox_settings(State(s): State<AppState>, a: Auth) -> Result<Json<InboxSettings>> {
    Ok(Json(
        inbox::settings(&s.db, a.household_id, a.user_id).await?,
    ))
}

/// Choose from which confidence my documents are accepted without me; none by default.
#[utoipa::path(put, path = "/inbox/settings", tag = "inbox", request_body = InboxSettings,
    responses((status = 200, body = InboxSettings)))]
async fn set_inbox_settings(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<InboxSettings>,
) -> Result<Json<InboxSettings>> {
    Ok(Json(
        inbox::set_settings(&s.db, a.household_id, a.user_id, input).await?,
    ))
}

/// Keep what the member changed on an item. It is used once the item is accepted.
#[utoipa::path(patch, path = "/inbox/{id}", tag = "inbox", request_body = FileRequest,
    responses((status = 200, body = InboxItem)))]
async fn edit_inbox_item(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(req): Json<FileRequest>,
) -> Result<Json<InboxItem>> {
    Ok(Json(inbox::edit(&s.db, &a.viewer(), id, req).await?))
}

#[utoipa::path(get, path = "/inbox/{id}", tag = "inbox", responses((status = 200, body = InboxItem)))]
async fn get_item(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<InboxItem>> {
    Ok(Json(inbox::get(&s.db, &a.viewer(), id).await?))
}

/// Delete an item (its file stays when a filed document uses it).
#[utoipa::path(delete, path = "/inbox/{id}", tag = "inbox", responses((status = 204)))]
async fn delete_item(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    inbox::delete(&s.db, &s.storage, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/inbox/{id}/file", tag = "inbox",
    responses((status = 200, description = "File bytes", content_type = "application/octet-stream")))]
async fn item_file(State(s): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> Result<Response> {
    let f = inbox::file_content(&s.db, &s.storage, &a.viewer(), id).await?;
    Ok(super::apps::documents::file_response(f, false))
}

/// Accept the item: file it where `target` says, or where it belongs. Omitted fields use what the
/// member saved, then what was extracted.
#[utoipa::path(post, path = "/inbox/{id}/file", tag = "inbox", request_body = FileRequest,
    responses((status = 200, body = InboxItem)))]
async fn file_item(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(req): Json<FileRequest>,
) -> Result<Json<InboxItem>> {
    Ok(Json(inbox::file(&s.db, &a.viewer(), id, req).await?))
}

#[utoipa::path(post, path = "/inbox/{id}/dismiss", tag = "inbox",
    responses((status = 200, body = InboxItem)))]
async fn dismiss_item(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<InboxItem>> {
    Ok(Json(inbox::dismiss(&s.db, &a.viewer(), id).await?))
}

#[utoipa::path(post, path = "/inbox/{id}/retry", tag = "inbox",
    responses((status = 200, body = InboxItem)))]
async fn retry_item(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<InboxItem>> {
    Ok(Json(inbox::retry(&s.db, &a.viewer(), id).await?))
}
