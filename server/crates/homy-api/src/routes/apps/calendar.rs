use crate::routes::files::{RevokeParams, ShareDecision};
use crate::routes::share::{ShareGrant, SharePassword};
use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
};
use chrono::Utc;
use homy_core::{
    Result,
    auth::{self, ApiToken, CreatedApiToken},
    calendar::{
        self, Event, EventSearchQuery, FeedStatus, FeedToken, IcsImportResult, NewEvent,
        Occurrence, RangeQuery, SkipOccurrence, UpdateEvent,
        calendars::{self as cals, Calendar, NewCalendar, UpdateCalendar},
        meetings::{self, CalendarSettings, MeetingLink, MeetingOption, NewMeeting},
        profiles,
        providers::{
            self, Account, AddRemoteCalendar, Availability, NewIcsCalendar, OAuthStart,
            RemoteCalendarEntry,
        },
        scheduling::{self, Answer},
        shares::{
            self, CalendarShareLink, NewCalendarShare, SharedCalendar, SharedEvent,
            SharedEventInput, UpdateCalendarShare,
        },
    },
    households::Role,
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
        .routes(routes!(search_events))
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
        .routes(routes!(calendar_providers))
        .routes(routes!(list_calendar_accounts))
        .routes(routes!(add_ics_calendar))
        .routes(routes!(delete_calendar_account))
        .routes(routes!(account_calendars, add_account_calendar))
        .routes(routes!(sync_account))
        .routes(routes!(oauth_start))
        .routes(routes!(oauth_callback))
        .routes(routes!(oauth_done))
        .routes(routes!(list_invitations))
        .routes(routes!(answer_event))
        .routes(routes!(guest_answer_page, guest_answer))
        .routes(routes!(get_calendar_settings, set_calendar_settings))
        .routes(routes!(meeting_options, create_meeting))
        .routes(routes!(list_calendar_shares, create_calendar_share))
        .routes(routes!(update_calendar_share, revoke_calendar_share))
        .routes(routes!(decide_calendar_share))
        .routes(routes!(calendar_link_info))
        .routes(routes!(calendar_link_unlock))
        .routes(routes!(calendar_link_events, add_calendar_link_event))
        .routes(routes!(
            calendar_link_event,
            update_calendar_link_event,
            delete_calendar_link_event
        ))
        .routes(routes!(skip_calendar_link_occurrence))
        .routes(routes!(calendar_link_ics))
}

/// Where answer links in invitation emails point: `HOMY_PUBLIC_URL`, else this request's origin.
fn base_url(s: &AppState, headers: &HeaderMap) -> String {
    s.public_url().unwrap_or_else(|| {
        let get = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
        let proto = get("x-forwarded-proto").unwrap_or("http");
        let host = get("x-forwarded-host")
            .or_else(|| get(header::HOST.as_str()))
            .unwrap_or("localhost:8787");
        format!("{proto}://{host}")
    })
}

/// The calendars the member can see: the Family's and their own.
#[utoipa::path(get, path = "/calendars", tag = "calendar",
    responses((status = 200, body = Vec<Calendar>)))]
async fn list_calendars(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Calendar>>> {
    // Opening the calendar refreshes external calendars that are a few minutes old.
    let (st, v) = (s.clone(), a.viewer());
    homy_logs::spawn(async move {
        let _ =
            providers::refresh_stale(&st.db, &st.config.calendar_providers, st.storage.key(), &v)
                .await;
    });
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

/// Find events by the words of their title or place: each once, at its next or last occurrence.
#[utoipa::path(get, path = "/events/search", tag = "calendar", params(EventSearchQuery),
    responses((status = 200, body = Vec<Occurrence>)))]
async fn search_events(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<EventSearchQuery>,
) -> Result<Json<Vec<Occurrence>>> {
    Ok(Json(
        calendar::search(&s.db, &a.viewer(), q, Utc::now()).await?,
    ))
}

#[utoipa::path(post, path = "/events", tag = "calendar", request_body = NewEvent,
    responses((status = 201, body = Event)))]
async fn create_event(
    State(s): State<AppState>,
    a: Auth,
    headers: HeaderMap,
    Json(mut input): Json<NewEvent>,
) -> Result<(StatusCode, Json<Event>)> {
    input.base_url = Some(base_url(&s, &headers));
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
    // Events of the member's calendars, or ones they are invited to.
    match calendar::get(&s.db, &a.viewer(), id).await {
        Err(homy_core::Error::NotFound(_)) => {
            Ok(Json(scheduling::get_invited(&s.db, &a.viewer(), id).await?))
        }
        r => Ok(Json(r?)),
    }
}

#[utoipa::path(patch, path = "/events/{id}", tag = "calendar", request_body = UpdateEvent,
    responses((status = 200, body = Event)))]
async fn update_event(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(mut input): Json<UpdateEvent>,
) -> Result<Json<Event>> {
    input.base_url = Some(base_url(&s, &headers));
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
    /// The calendar to import into (default: the default calendar of the space
    /// the member's new items go to).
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
        calendar::import_ics(&s.db, &a.viewer(), &up.bytes, &tz, calendar_id, None).await?,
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
pub(crate) struct NewAppPassword {
    /// Which device or app it is for, e.g. "Ana's iPhone".
    pub(crate) name: String,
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
pub(crate) struct NewDeviceProfile {
    /// The device, e.g. "Ana's iPhone"; it names the app password.
    pub(crate) name: String,
    /// The address the app reaches this server at; the device uses the same one.
    pub(crate) server_url: String,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct DeviceProfileLink {
    /// Path of the profile on this server, to open in the system browser. Works once, for 15
    /// minutes, without a session.
    pub(crate) path: String,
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

// ---------------------------------------------------------------- external calendars

/// Which providers this server can connect to.
#[utoipa::path(get, path = "/calendar/providers", tag = "calendar",
    responses((status = 200, body = Availability)))]
async fn calendar_providers(State(s): State<AppState>, _a: Auth) -> Result<Json<Availability>> {
    let mut a = providers::availability(&s.db, &s.config.calendar_providers).await?;
    a.email = s.config.mail.is_some();
    Ok(Json(a))
}

/// My connected calendar accounts.
#[utoipa::path(get, path = "/calendar/accounts", tag = "calendar",
    responses((status = 200, body = Vec<Account>)))]
async fn list_calendar_accounts(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Account>>> {
    Ok(Json(providers::list_accounts(&s.db, &a).await?))
}

/// Subscribe to an ICS link: a read-only calendar, read again every 15 minutes.
#[utoipa::path(post, path = "/calendar/accounts/ics", tag = "calendar",
    request_body = NewIcsCalendar, responses((status = 201, body = Calendar), (status = 400)))]
async fn add_ics_calendar(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewIcsCalendar>,
) -> Result<(StatusCode, Json<Calendar>)> {
    let manager = a.role >= Role::Admin;
    let cal = providers::add_ics(
        &s.db,
        &s.config.calendar_providers,
        s.storage.key(),
        &a,
        manager,
        input,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(cal)))
}

/// Disconnect an account: its calendars leave Homy; nothing changes on the provider.
#[utoipa::path(delete, path = "/calendar/accounts/{id}", tag = "calendar",
    responses((status = 204)))]
async fn delete_calendar_account(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    providers::delete_account(&s.db, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The calendars of one of my accounts, and which are already in Homy.
#[utoipa::path(get, path = "/calendar/accounts/{id}/calendars", tag = "calendar",
    responses((status = 200, body = Vec<RemoteCalendarEntry>)))]
async fn account_calendars(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<RemoteCalendarEntry>>> {
    Ok(Json(
        providers::remote_calendars(&s.db, &s.config.calendar_providers, s.storage.key(), &a, id)
            .await?,
    ))
}

/// Add a calendar of an account to Homy, as mine or the Family's.
#[utoipa::path(post, path = "/calendar/accounts/{id}/calendars", tag = "calendar",
    request_body = AddRemoteCalendar, responses((status = 201, body = Calendar)))]
async fn add_account_calendar(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<AddRemoteCalendar>,
) -> Result<(StatusCode, Json<Calendar>)> {
    let manager = a.role >= Role::Admin;
    let cal = providers::add_remote(
        &s.db,
        &s.config.calendar_providers,
        s.storage.key(),
        &a,
        manager,
        id,
        input,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(cal)))
}

/// Sync an account's calendars now.
#[utoipa::path(post, path = "/calendar/accounts/{id}/sync", tag = "calendar",
    responses((status = 204)))]
async fn sync_account(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    providers::sync_account(&s.db, &s.config.calendar_providers, s.storage.key(), &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, ToSchema)]
struct OAuthUrl {
    /// The provider's sign-in page, to open in the browser.
    url: String,
}

/// Start connecting a Google (`google`) or Microsoft (`microsoft`) account.
#[utoipa::path(post, path = "/calendar/oauth/{provider}/start", tag = "calendar",
    request_body = OAuthStart, responses((status = 200, body = OAuthUrl), (status = 400)))]
async fn oauth_start(
    State(s): State<AppState>,
    a: Auth,
    Path(provider): Path<String>,
    Json(mut input): Json<OAuthStart>,
) -> Result<Json<OAuthUrl>> {
    // The address registered with Google and Microsoft, when the server knows it.
    if let Some(public) = s.public_url() {
        input.server_url = public;
    }
    let url = providers::oauth_start(
        &s.db,
        &s.config.calendar_providers,
        s.storage.key(),
        &a,
        &provider,
        input,
    )
    .await?;
    Ok(Json(OAuthUrl { url }))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct OAuthCallback {
    state: String,
    code: Option<String>,
    error: Option<String>,
}

/// Where Google and Microsoft send the browser back. No session needed.
#[utoipa::path(get, path = "/calendar/oauth/callback", tag = "calendar", params(OAuthCallback),
    responses((status = 303), (status = 404)))]
async fn oauth_callback(
    State(s): State<AppState>,
    Query(q): Query<OAuthCallback>,
) -> Result<impl IntoResponse> {
    let to = providers::oauth_finish(
        &s.db,
        &s.config.calendar_providers,
        s.storage.key(),
        &q.state,
        q.code.as_deref(),
        q.error.as_deref(),
    )
    .await?;
    Ok(axum::response::Redirect::to(&to))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct OAuthDone {
    #[serde(rename = "calendarAccount")]
    calendar_account: Option<String>,
    #[serde(rename = "calendarError")]
    calendar_error: Option<String>,
    #[serde(rename = "meetingAccount")]
    meeting_account: Option<String>,
}

/// The page the system browser lands on after a sign-in started from the desktop or phone app:
/// it tells the member to go back to Homy. No session needed.
#[utoipa::path(get, path = "/calendar/oauth/done", tag = "calendar", params(OAuthDone),
    responses((status = 200, content_type = "text/html", body = String)))]
async fn oauth_done(Query(q): Query<OAuthDone>) -> impl IntoResponse {
    let (title, body) = match (&q.calendar_account, &q.calendar_error) {
        (_, Some(e)) => ("Not connected", html_escape(e)),
        (Some(_), None) => (
            "Account connected",
            "Go back to Homy to pick the calendars to add.".to_string(),
        ),
        (None, None) if q.meeting_account.is_some() => (
            "Account connected",
            "Go back to Homy to add meeting links.".to_string(),
        ),
        _ => ("Homy", String::new()),
    };
    axum::response::Html(format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>{title}</title></head>\
         <body style=\"font-family:system-ui,sans-serif;max-width:32rem;margin:4rem auto;padding:0 1.5rem;line-height:1.5\">\
         <h1 style=\"font-weight:500\">{title}</h1><p>{body}</p></body></html>"
    ))
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Queue the sync of external calendars that are due, every minute.
pub fn schedule_external_sync(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            homy_logs::new_trace(&state.logs, async {
                if let Err(e) = providers::queue_due(&state.db).await {
                    tracing::warn!("external calendar sync: {e}");
                }
            })
            .await;
        }
    })
}

/// Send due event reminders to linked chats every minute, for as long as the server runs.
pub fn schedule_reminders(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            homy_logs::new_trace(&state.logs, async {
                match calendar::reminders::run_due(&state.db, &state.config.channels, Utc::now())
                    .await
                {
                    Ok(0) => {}
                    Ok(n) => tracing::info!(sent = n, "calendar reminders sent"),
                    Err(e) => tracing::warn!("calendar reminders: {e}"),
                }
            })
            .await;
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

// ---------------------------------------------------------------- invitations and meetings

/// Upcoming events the member was invited to and hasn't answered.
#[utoipa::path(get, path = "/calendar/invitations", tag = "calendar",
    responses((status = 200, body = Vec<Event>)))]
async fn list_invitations(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Event>>> {
    Ok(Json(scheduling::invitations(&s.db, &a.viewer()).await?))
}

/// Answer an invitation: accepted, tentative or declined.
#[utoipa::path(post, path = "/events/{id}/answer", tag = "calendar", request_body = Answer,
    responses((status = 200, body = Event), (status = 404)))]
async fn answer_event(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<Answer>,
) -> Result<Json<Event>> {
    Ok(Json(
        scheduling::answer(&s.db, &a.viewer(), id, input).await?,
    ))
}

fn page(title: &str, body: &str) -> axum::response::Html<String> {
    axum::response::Html(format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <meta name=\"robots\" content=\"noindex\">\
         <title>{}</title></head>\
         <body style=\"font-family:system-ui,sans-serif;max-width:32rem;margin:4rem auto;padding:0 1.5rem;line-height:1.5\">\
         {body}</body></html>",
        html_escape(title)
    ))
}

fn guest_page(token: &str, g: &scheduling::GuestView, done: bool) -> axum::response::Html<String> {
    let mut body = format!(
        "<h1 style=\"font-weight:500\">{}</h1>",
        html_escape(&g.title)
    );
    body += &format!("<p>{}</p>", html_escape(&g.when));
    if !g.location.is_empty() {
        body += &format!("<p>{}</p>", html_escape(&g.location));
    }
    if let Some(url) = &g.meeting_url {
        body += &format!("<p><a href=\"{0}\">{0}</a></p>", html_escape(url));
    }
    if !g.organizer.is_empty() {
        body += &format!("<p>Invited by {}</p>", html_escape(&g.organizer));
    }
    let answer = match g.partstat.as_str() {
        "accepted" => "You're going.",
        "tentative" => "You might go.",
        "declined" => "You're not going.",
        _ => "Will you go?",
    };
    if done {
        body += "<p><strong>Thanks, your answer was sent.</strong></p>";
    }
    body += &format!("<p>{answer}</p>");
    // A form, so that link scanners opening the page don't answer for the guest.
    body += &format!(
        "<form method=\"post\" action=\"{}\" style=\"display:flex;gap:.5rem\">",
        html_escape(token)
    );
    for (value, label) in [
        ("accepted", "Yes"),
        ("tentative", "Maybe"),
        ("declined", "No"),
    ] {
        body += &format!(
            "<button name=\"answer\" value=\"{value}\" style=\"padding:.5rem 1rem\">{label}</button>"
        );
    }
    body += "</form>";
    page(&g.title, &body)
}

/// The page an outside guest opens from an invitation email. No session needed.
#[utoipa::path(get, path = "/calendar/answer/{token}", tag = "calendar",
    responses((status = 200, content_type = "text/html", body = String), (status = 404)))]
async fn guest_answer_page(
    State(s): State<AppState>,
    Path(token): Path<String>,
) -> Result<impl IntoResponse> {
    let g = scheduling::guest_view(&s.db, s.storage.key(), &token).await?;
    Ok(guest_page(&token, &g, false))
}

#[derive(Deserialize, ToSchema)]
struct GuestAnswer {
    answer: String,
}

/// An outside guest answers from the answer page. No session needed.
#[utoipa::path(post, path = "/calendar/answer/{token}", tag = "calendar",
    request_body(content = GuestAnswer, content_type = "application/x-www-form-urlencoded"),
    responses((status = 200, content_type = "text/html", body = String), (status = 404)))]
async fn guest_answer(
    State(s): State<AppState>,
    Path(token): Path<String>,
    axum::Form(input): axum::Form<GuestAnswer>,
) -> Result<impl IntoResponse> {
    scheduling::answer_by_token(&s.db, s.storage.key(), &token, &input.answer).await?;
    let g = scheduling::guest_view(&s.db, s.storage.key(), &token).await?;
    Ok(guest_page(&token, &g, true))
}

/// The household's Calendar settings: which meeting providers are offered.
#[utoipa::path(get, path = "/calendar/settings", tag = "calendar",
    responses((status = 200, body = CalendarSettings)))]
async fn get_calendar_settings(
    State(s): State<AppState>,
    a: Auth,
) -> Result<Json<CalendarSettings>> {
    Ok(Json(meetings::settings(&s.db, a.household_id).await?))
}

/// Change the household's Calendar settings (owner and admins).
#[utoipa::path(put, path = "/calendar/settings", tag = "calendar", request_body = CalendarSettings,
    responses((status = 200, body = CalendarSettings), (status = 403)))]
async fn set_calendar_settings(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<CalendarSettings>,
) -> Result<Json<CalendarSettings>> {
    Ok(Json(meetings::set_settings(&s.db, &a, input).await?))
}

/// The meeting providers the member can add a link with.
#[utoipa::path(get, path = "/calendar/meetings", tag = "calendar",
    responses((status = 200, body = Vec<MeetingOption>)))]
async fn meeting_options(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<MeetingOption>>> {
    Ok(Json(
        meetings::options(&s.db, &s.config.calendar_providers, &a).await?,
    ))
}

/// Create a meeting link (Jitsi, Google Meet, Teams or Zoom).
#[utoipa::path(post, path = "/calendar/meetings", tag = "calendar", request_body = NewMeeting,
    responses((status = 201, body = MeetingLink), (status = 400)))]
async fn create_meeting(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewMeeting>,
) -> Result<(StatusCode, Json<MeetingLink>)> {
    let link = meetings::create(
        &s.db,
        &s.config.calendar_providers,
        s.storage.key(),
        &a,
        input,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(link)))
}

// ---------------------------------------------------------------- links to calendars

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct CalendarSharesParams {
    /// Every link of the household (managers).
    all: Option<bool>,
}

/// The member's links to calendars (a manager's: everyone's, with `all`).
#[utoipa::path(get, path = "/calendar-shares", tag = "calendar", params(CalendarSharesParams),
    responses((status = 200, body = Vec<CalendarShareLink>)))]
async fn list_calendar_shares(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<CalendarSharesParams>,
) -> Result<Json<Vec<CalendarShareLink>>> {
    let url = s.public_url();
    let all = p.all.unwrap_or(false);
    Ok(Json(
        shares::list(&s.db, s.storage.key(), &a, url.as_deref(), all).await?,
    ))
}

/// Make a link anyone can open to see one or several calendars.
#[utoipa::path(post, path = "/calendar-shares", tag = "calendar", request_body = NewCalendarShare,
    responses((status = 201, body = CalendarShareLink), (status = 400), (status = 404)))]
async fn create_calendar_share(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewCalendarShare>,
) -> Result<(StatusCode, Json<CalendarShareLink>)> {
    let url = s.public_url();
    let link = shares::create(&s.db, s.storage.key(), &a, url.as_deref(), input).await?;
    Ok((StatusCode::CREATED, Json(link)))
}

/// Change a link to calendars without changing its address (its creator, or a manager).
#[utoipa::path(patch, path = "/calendar-shares/{id}", tag = "calendar", request_body = UpdateCalendarShare,
    responses((status = 200, body = CalendarShareLink), (status = 400), (status = 404)))]
async fn update_calendar_share(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateCalendarShare>,
) -> Result<Json<CalendarShareLink>> {
    let url = s.public_url();
    Ok(Json(
        shares::update(&s.db, s.storage.key(), &a, url.as_deref(), id, input).await?,
    ))
}

/// Stop a link to calendars, or delete one that is over (its creator, or a manager).
#[utoipa::path(delete, path = "/calendar-shares/{id}", tag = "calendar", params(RevokeParams),
    responses((status = 204), (status = 404), (status = 409)))]
async fn revoke_calendar_share(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(p): Query<RevokeParams>,
) -> Result<StatusCode> {
    if p.forever.unwrap_or(false) {
        shares::forget(&s.db, s.storage.key(), &a, id).await?;
    } else {
        shares::revoke(&s.db, &a, id).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// A guardian lets a child's link to calendars work, or refuses it.
#[utoipa::path(post, path = "/calendar-shares/{id}/decision", tag = "calendar",
    request_body = ShareDecision, responses((status = 204), (status = 403), (status = 404)))]
async fn decide_calendar_share(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(d): Json<ShareDecision>,
) -> Result<StatusCode> {
    shares::decide(&s.db, &a, id, d.approve).await?;
    Ok(StatusCode::NO_CONTENT)
}

// What visitors open: no account, only the link's token (and the grant `unlock` gives).

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct CalendarLinkParams {
    /// What `unlock` gave, for a link with a password.
    grant: Option<String>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct CalendarLinkRange {
    /// What `unlock` gave, for a link with a password.
    grant: Option<String>,
    /// First day (inclusive), in `tz`.
    from: chrono::NaiveDate,
    /// Last day (inclusive), in `tz`.
    to: chrono::NaiveDate,
    /// The visitor's IANA time zone (default UTC).
    tz: Option<String>,
}

/// What a link to calendars shows.
#[derive(Serialize, ToSchema)]
pub struct SharedCalendarsInfo {
    /// A password is needed first.
    pub locked: bool,
    /// What the link is called: its own name, else those of its calendars (empty while locked).
    pub name: String,
    /// The events can be saved as an .ics file.
    pub allow_download: bool,
    /// Visitors see (and, where they may, write) the events' notes.
    pub include_notes: bool,
    pub expires_at: Option<chrono::DateTime<Utc>>,
    /// Its calendars (none while locked).
    pub calendars: Vec<SharedCalendar>,
}

/// What a link to calendars shows; counts a visit.
#[utoipa::path(get, path = "/k/{token}", tag = "share", params(CalendarLinkParams),
    responses((status = 200, body = SharedCalendarsInfo), (status = 404)))]
async fn calendar_link_info(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<CalendarLinkParams>,
) -> Result<Json<SharedCalendarsInfo>> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    if !o.locked {
        shares::viewed(&s.db, o.id).await?;
    }
    Ok(Json(SharedCalendarsInfo {
        locked: o.locked,
        name: o.name(),
        allow_download: o.allow_download,
        include_notes: o.include_notes,
        expires_at: o.expires_at,
        calendars: o.calendars(),
    }))
}

/// Give the password of a link to calendars.
#[utoipa::path(post, path = "/k/{token}/unlock", tag = "share", request_body = SharePassword,
    responses((status = 200, body = ShareGrant), (status = 401), (status = 404)))]
async fn calendar_link_unlock(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Json(input): Json<SharePassword>,
) -> Result<Json<ShareGrant>> {
    let grant = shares::unlock(&s.db, &token, &input.password).await?;
    Ok(Json(ShareGrant { grant }))
}

/// The events of a link between two days.
#[utoipa::path(get, path = "/k/{token}/events", tag = "share", params(CalendarLinkRange),
    responses((status = 200, body = Vec<Occurrence>), (status = 401), (status = 404)))]
async fn calendar_link_events(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<CalendarLinkRange>,
) -> Result<Json<Vec<Occurrence>>> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    let q = RangeQuery {
        from: p.from,
        to: p.to,
        tz: p.tz,
        space: None,
        calendars: None,
        todo: None,
    };
    Ok(Json(o.range(&s.db, q).await?))
}

/// Add an event through a link that allows it.
#[utoipa::path(post, path = "/k/{token}/events", tag = "share", params(CalendarLinkParams),
    request_body = SharedEventInput,
    responses((status = 201, body = SharedEvent), (status = 400), (status = 401),
        (status = 403), (status = 404)))]
async fn add_calendar_link_event(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<CalendarLinkParams>,
    Json(input): Json<SharedEventInput>,
) -> Result<(StatusCode, Json<SharedEvent>)> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    Ok((StatusCode::CREATED, Json(o.add(&s.db, input).await?)))
}

/// An event of a link.
#[utoipa::path(get, path = "/k/{token}/events/{id}", tag = "share", params(CalendarLinkParams),
    responses((status = 200, body = SharedEvent), (status = 401), (status = 404)))]
async fn calendar_link_event(
    State(s): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Query(p): Query<CalendarLinkParams>,
) -> Result<Json<SharedEvent>> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    Ok(Json(o.get(&s.db, id).await?))
}

/// Change an event through a link that allows it: every occurrence when it repeats.
#[utoipa::path(patch, path = "/k/{token}/events/{id}", tag = "share",
    params(CalendarLinkParams), request_body = SharedEventInput,
    responses((status = 200, body = SharedEvent), (status = 400), (status = 401),
        (status = 403), (status = 404)))]
async fn update_calendar_link_event(
    State(s): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Query(p): Query<CalendarLinkParams>,
    Json(input): Json<SharedEventInput>,
) -> Result<Json<SharedEvent>> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    // Never the request's own host: a visitor would choose where the guests' emails lead.
    Ok(Json(o.change(&s.db, id, input, s.public_url()).await?))
}

/// Delete an event through a link that allows it: every occurrence when it repeats.
#[utoipa::path(delete, path = "/k/{token}/events/{id}", tag = "share",
    params(CalendarLinkParams),
    responses((status = 204), (status = 401), (status = 403), (status = 404)))]
async fn delete_calendar_link_event(
    State(s): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Query(p): Query<CalendarLinkParams>,
) -> Result<StatusCode> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    o.remove(&s.db, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Skip one occurrence of an event through a link that allows it.
#[utoipa::path(post, path = "/k/{token}/events/{id}/skip", tag = "share",
    params(CalendarLinkParams), request_body = SkipOccurrence,
    responses((status = 200, body = SharedEvent), (status = 401), (status = 403),
        (status = 404)))]
async fn skip_calendar_link_occurrence(
    State(s): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Query(p): Query<CalendarLinkParams>,
    Json(input): Json<SkipOccurrence>,
) -> Result<Json<SharedEvent>> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    Ok(Json(o.skip(&s.db, id, input).await?))
}

/// The events of a link as an .ics file, when the link allows downloads.
#[utoipa::path(get, path = "/k/{token}/calendar.ics", tag = "share", params(CalendarLinkParams),
    responses((status = 200, content_type = "text/calendar", body = String),
        (status = 401), (status = 403), (status = 404)))]
async fn calendar_link_ics(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<CalendarLinkParams>,
) -> Result<impl IntoResponse> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    let (name, body) = o.ics(&s.db).await?;
    let ascii: String = (name.chars())
        .map(|c| if c.is_ascii() { c } else { '_' })
        .collect();
    Ok((
        [
            (
                header::CONTENT_TYPE,
                "text/calendar; charset=utf-8".to_string(),
            ),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{ascii}\""),
            ),
        ],
        body,
    ))
}
