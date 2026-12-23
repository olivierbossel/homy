use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{StatusCode, header},
    response::IntoResponse,
};
use chrono::Utc;
use homy_core::{
    Result,
    auth::{self, ApiToken, CreatedApiToken},
    calendar::{
        self, Event, FeedStatus, FeedToken, IcsImportResult, NewEvent, Occurrence, RangeQuery,
        SkipOccurrence, UpdateEvent,
        calendars::{self as cals, Calendar, NewCalendar, UpdateCalendar},
        profiles,
    },
    households::Role,
    spaces::Space,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    let import = OpenApiRouter::new()
        .routes(routes!(import_events))
        .layer(DefaultBodyLimit::disable());
    OpenApiRouter::new()
        .merge(import)
        .routes(routes!(list_calendars, create_calendar))
        .routes(routes!(update_calendar, delete_calendar))
        .routes(routes!(list_events, create_event))
        .routes(routes!(get_event, update_event, delete_event))
        .routes(routes!(skip_event_occurrence))
        .routes(routes!(
            calendar_feed_status,
            rotate_calendar_feed,
            revoke_calendar_feed
        ))
        .routes(routes!(calendar_feed_ics))
        .routes(routes!(list_app_passwords, create_app_password))
        .routes(routes!(revoke_app_password))
        .routes(routes!(create_device_profile))
        .routes(routes!(device_profile))
}

/// The calendars the member can see: the Family's and their own.
#[utoipa::path(get, path = "/calendars", tag = "calendar",
    responses((status = 200, body = Vec<Calendar>)))]
async fn list_calendars(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Calendar>>> {
    Ok(Json(cals::list(&s.db, &a.viewer()).await?))
}

/// Create a calendar. Family calendars are for the owner and admins.
#[utoipa::path(post, path = "/calendars", tag = "calendar", request_body = NewCalendar,
    responses((status = 201, body = Calendar), (status = 403)))]
async fn create_calendar(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewCalendar>,
) -> Result<(StatusCode, Json<Calendar>)> {
    let c = cals::create(&s.db, &a.viewer(), a.role >= Role::Admin, input).await?;
    Ok((StatusCode::CREATED, Json(c)))
}

/// Change a calendar, or hide it from the member's view.
#[utoipa::path(patch, path = "/calendars/{id}", tag = "calendar", request_body = UpdateCalendar,
    responses((status = 200, body = Calendar), (status = 403)))]
async fn update_calendar(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateCalendar>,
) -> Result<Json<Calendar>> {
    Ok(Json(
        cals::update(&s.db, &a.viewer(), a.role >= Role::Admin, id, input).await?,
    ))
}

/// Delete a calendar and its events.
#[utoipa::path(delete, path = "/calendars/{id}", tag = "calendar",
    responses((status = 204), (status = 403)))]
async fn delete_calendar(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    cals::delete(&s.db, &a.viewer(), a.role >= Role::Admin, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Calendar items (event occurrences, bills due, renewals) between two days.
#[utoipa::path(get, path = "/events", tag = "calendar", params(RangeQuery),
    responses((status = 200, body = Vec<Occurrence>)))]
async fn list_events(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<RangeQuery>,
) -> Result<Json<Vec<Occurrence>>> {
    Ok(Json(calendar::range(&s.db, &a.viewer(), a.apps, q).await?))
}

#[utoipa::path(post, path = "/events", tag = "calendar", request_body = NewEvent,
    responses((status = 201, body = Event)))]
async fn create_event(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewEvent>,
) -> Result<(StatusCode, Json<Event>)> {
    let e = calendar::create(&s.db, &a.viewer(), input).await?;
    Ok((StatusCode::CREATED, Json(e)))
}

#[utoipa::path(get, path = "/events/{id}", tag = "calendar",
    responses((status = 200, body = Event)))]
async fn get_event(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Event>> {
    Ok(Json(calendar::get(&s.db, &a.viewer(), id).await?))
}

#[utoipa::path(patch, path = "/events/{id}", tag = "calendar", request_body = UpdateEvent,
    responses((status = 200, body = Event)))]
async fn update_event(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateEvent>,
) -> Result<Json<Event>> {
    Ok(Json(calendar::update(&s.db, &a.viewer(), id, input).await?))
}

#[utoipa::path(delete, path = "/events/{id}", tag = "calendar",
    responses((status = 204)))]
async fn delete_event(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    calendar::delete(&s.db, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Skip one occurrence of a recurring event.
#[utoipa::path(post, path = "/events/{id}/skip", tag = "calendar", request_body = SkipOccurrence,
    responses((status = 200, body = Event)))]
async fn skip_event_occurrence(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<SkipOccurrence>,
) -> Result<Json<Event>> {
    Ok(Json(calendar::skip(&s.db, &a.viewer(), id, input).await?))
}

#[derive(ToSchema)]
#[allow(dead_code)]
struct IcsForm {
    /// An iCalendar (.ics) file.
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
    /// IANA time zone for floating times (default UTC).
    tz: Option<String>,
    /// The calendar to import into (default: the Family's default calendar).
    calendar_id: Option<Uuid>,
}

/// Import an .ics file; events with a known UID are updated.
#[utoipa::path(post, path = "/events/import", tag = "calendar",
    request_body(content = IcsForm, content_type = "multipart/form-data"),
    responses((status = 200, body = IcsImportResult)))]
async fn import_events(
    State(s): State<AppState>,
    a: Auth,
    form: Multipart,
) -> Result<Json<IcsImportResult>> {
    let up = crate::routes::upload::read(form, s.config.max_upload_bytes).await?;
    let tz = up.field("tz").unwrap_or_else(|| "UTC".into());
    let calendar_id = up
        .field("calendar_id")
        .filter(|c| !c.is_empty())
        .map(|c| Uuid::parse_str(&c))
        .transpose()
        .map_err(|_| homy_core::Error::validation("invalid calendar id"))?;
    Ok(Json(
        calendar::import_ics(
            &s.db,
            &a.viewer(),
            &up.bytes,
            &tz,
            calendar_id,
            Space::Family,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/calendar/feed", tag = "calendar",
    responses((status = 200, body = FeedStatus)))]
async fn calendar_feed_status(State(s): State<AppState>, a: Auth) -> Result<Json<FeedStatus>> {
    Ok(Json(
        calendar::feed_status(&s.db, a.household_id, a.user_id).await?,
    ))
}

/// Create a new private feed link (the previous one stops working).
#[utoipa::path(post, path = "/calendar/feed", tag = "calendar",
    responses((status = 200, body = FeedToken)))]
async fn rotate_calendar_feed(State(s): State<AppState>, a: Auth) -> Result<Json<FeedToken>> {
    Ok(Json(
        calendar::rotate_feed(&s.db, a.household_id, a.user_id).await?,
    ))
}

#[utoipa::path(delete, path = "/calendar/feed", tag = "calendar",
    responses((status = 204)))]
async fn revoke_calendar_feed(State(s): State<AppState>, a: Auth) -> Result<StatusCode> {
    calendar::revoke_feed(&s.db, a.household_id, a.user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// My app passwords for calendar apps (CalDAV), without their secrets.
#[utoipa::path(get, path = "/calendar/app-passwords", tag = "calendar",
    responses((status = 200, body = Vec<ApiToken>)))]
async fn list_app_passwords(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<ApiToken>>> {
    Ok(Json(auth::list_app_passwords(&s.db, &a).await?))
}

#[derive(Deserialize, ToSchema)]
struct NewAppPassword {
    /// Which device or app it is for, e.g. "Ana's iPhone".
    name: String,
}

/// Create an app password: sign in to CalDAV with your email and it. Shown once.
#[utoipa::path(post, path = "/calendar/app-passwords", tag = "calendar",
    request_body = NewAppPassword, responses((status = 201, body = CreatedApiToken)))]
async fn create_app_password(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewAppPassword>,
) -> Result<(StatusCode, Json<CreatedApiToken>)> {
    let t = auth::create_app_password(&s.db, &a, &input.name).await?;
    Ok((StatusCode::CREATED, Json(t)))
}

#[utoipa::path(delete, path = "/calendar/app-passwords/{id}", tag = "calendar",
    responses((status = 204)))]
async fn revoke_app_password(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    auth::revoke_app_password(&s.db, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
struct NewDeviceProfile {
    /// The device, e.g. "Ana's iPhone"; it names the app password.
    name: String,
    /// The address the app reaches this server at; the device uses the same one.
    server_url: String,
}

#[derive(Serialize, ToSchema)]
struct DeviceProfileLink {
    /// Path of the profile on this server, to open in the system browser. Works once, for 15
    /// minutes, without a session.
    path: String,
}

/// A one-use link to an Apple configuration profile that adds my calendars to an iPhone, iPad or
/// Mac.
#[utoipa::path(post, path = "/calendar/devices/profile", tag = "calendar",
    request_body = NewDeviceProfile, responses((status = 201, body = DeviceProfileLink)))]
async fn create_device_profile(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewDeviceProfile>,
) -> Result<(StatusCode, Json<DeviceProfileLink>)> {
    let token = profiles::create_link(&s.db, &a, &input.name, &input.server_url).await?;
    Ok((
        StatusCode::CREATED,
        Json(DeviceProfileLink {
            path: format!("/api/calendar/profile/{token}.mobileconfig"),
        }),
    ))
}

/// The configuration profile behind a link; makes its app password. No session needed.
#[utoipa::path(get, path = "/calendar/profile/{file}", tag = "calendar",
    responses((status = 200, content_type = "application/x-apple-aspen-config", body = String),
        (status = 404)))]
async fn device_profile(
    State(s): State<AppState>,
    Path(file): Path<String>,
) -> Result<impl IntoResponse> {
    let token = file.strip_suffix(".mobileconfig").unwrap_or(&file);
    let body = profiles::redeem(&s.db, token).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/x-apple-aspen-config"),
            (header::CACHE_CONTROL, "no-store"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"homy-calendars.mobileconfig\"",
            ),
        ],
        body,
    ))
}

/// Send due event reminders to linked chats every minute, for as long as the server runs.
pub fn schedule_reminders(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            match calendar::reminders::run_due(&state.db, &state.config.channels, Utc::now()).await
            {
                Ok(0) => {}
                Ok(n) => tracing::info!(sent = n, "calendar reminders sent"),
                Err(e) => tracing::warn!("calendar reminders: {e}"),
            }
        }
    })
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct FeedQuery {
    token: String,
}

/// A member's calendar (theirs and the Family's) as ICS, for subscribing from other calendar apps. No session needed.
#[utoipa::path(get, path = "/calendar/feed.ics", tag = "calendar", params(FeedQuery),
    responses((status = 200, content_type = "text/calendar", body = String), (status = 404)))]
async fn calendar_feed_ics(
    State(s): State<AppState>,
    Query(q): Query<FeedQuery>,
) -> Result<impl IntoResponse> {
    let (hid, user_id) = calendar::feed_owner(&s.db, &q.token).await?;
    // The member's own calendar plus the Family's, with the apps they can use.
    let member = homy_core::members::context(&s.db, hid, user_id).await?;
    member.apps.require(homy_core::apps::AppId::Calendar)?;
    let viewer = homy_core::spaces::Viewer::of(&member);
    let body = calendar::export_ics(&s.db, &viewer, member.apps, Utc::now().date_naive()).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "text/calendar; charset=utf-8"),
            (header::CACHE_CONTROL, "private, max-age=300"),
        ],
        body,
    ))
}
