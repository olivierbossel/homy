//! External apps: what members do with them, the API the apps call (`/ext/v1`), and the files of
//! their sealed frame.

use crate::{
    extract::{Auth, bearer},
    state::AppState,
};
use axum::{
    Json,
    extract::{FromRequestParts, Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
};
use homy_core::{
    Error, Result,
    external::{
        self, AllowExternal, Caller, ExternalApp, InstallExternal, MemberApp, OpenedExternal,
        records::{self, ListQuery, NewRecord, Record, RecordPage, UpdateRecord},
    },
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_external_apps))
        .routes(routes!(
            install_external_app,
            update_external_app,
            remove_external_app
        ))
        .routes(routes!(external_app_usage))
        .routes(routes!(external_app_members))
        .routes(routes!(set_external_app_member))
        .routes(routes!(allow_external_app))
        .routes(routes!(open_external_app))
        .routes(routes!(ext_me))
        .routes(routes!(ext_marks))
        .routes(routes!(ext_records, ext_add_record))
        .routes(routes!(ext_record, ext_update_record, ext_delete_record))
}

/// The packages that come with Homy: all of them for the owner, for others those they have.
#[utoipa::path(get, path = "/external-apps", tag = "external-apps",
    responses((status = 200, body = Vec<ExternalApp>)))]
async fn list_external_apps(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<ExternalApp>>> {
    Ok(Json(external::list(&s.db, &a).await?))
}

/// Install an app, or grant what its new version also asks for. Owner only.
#[utoipa::path(put, path = "/external-apps/{app}", tag = "external-apps", request_body = InstallExternal,
    responses((status = 204), (status = 403), (status = 404), (status = 409)))]
async fn install_external_app(
    State(s): State<AppState>,
    a: Auth,
    Path(app): Path<String>,
    Json(i): Json<InstallExternal>,
) -> Result<StatusCode> {
    external::install(&s.db, &a, &app, i).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
struct Enabled {
    enabled: bool,
}

/// Turn an app on or off for the household; its records stay. Owner only.
#[utoipa::path(patch, path = "/external-apps/{app}", tag = "external-apps", request_body = Enabled,
    responses((status = 204), (status = 403), (status = 404)))]
async fn update_external_app(
    State(s): State<AppState>,
    a: Auth,
    Path(app): Path<String>,
    Json(e): Json<Enabled>,
) -> Result<StatusCode> {
    external::set_enabled(&s.db, &a, &app, e.enabled).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Remove an app and its records, for every member. Owner only.
#[utoipa::path(delete, path = "/external-apps/{app}", tag = "external-apps",
    responses((status = 204), (status = 403), (status = 404)))]
async fn remove_external_app(
    State(s): State<AppState>,
    a: Auth,
    Path(app): Path<String>,
) -> Result<StatusCode> {
    external::remove(&s.db, &a, &app).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, ToSchema)]
struct ExternalUsage {
    records: i64,
}

/// How many records removing the app would delete. Owner only.
#[utoipa::path(get, path = "/external-apps/{app}/usage", tag = "external-apps",
    responses((status = 200, body = ExternalUsage), (status = 403), (status = 404)))]
async fn external_app_usage(
    State(s): State<AppState>,
    a: Auth,
    Path(app): Path<String>,
) -> Result<Json<ExternalUsage>> {
    let records = external::record_count(&s.db, &a, &app).await?;
    Ok(Json(ExternalUsage { records }))
}

/// Who has the app. Owner only.
#[utoipa::path(get, path = "/external-apps/{app}/members", tag = "external-apps",
    responses((status = 200, body = Vec<MemberApp>), (status = 403), (status = 404)))]
async fn external_app_members(
    State(s): State<AppState>,
    a: Auth,
    Path(app): Path<String>,
) -> Result<Json<Vec<MemberApp>>> {
    Ok(Json(external::members(&s.db, &a, &app).await?))
}

/// Turn the app on or off for one member. Owner only.
#[utoipa::path(put, path = "/external-apps/{app}/members/{user_id}", tag = "external-apps",
    request_body = Enabled, responses((status = 204), (status = 403), (status = 404)))]
async fn set_external_app_member(
    State(s): State<AppState>,
    a: Auth,
    Path((app, user)): Path<(String, Uuid)>,
    Json(e): Json<Enabled>,
) -> Result<StatusCode> {
    external::set_member(&s.db, &a, &app, user, e.enabled).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What the app may do with a member's own data: each adult for themselves, the owner for a child.
#[utoipa::path(put, path = "/external-apps/{app}/allowed/{user_id}", tag = "external-apps",
    request_body = AllowExternal, responses((status = 204), (status = 403), (status = 404)))]
async fn allow_external_app(
    State(s): State<AppState>,
    a: Auth,
    Path((app, user)): Path<(String, Uuid)>,
    Json(p): Json<AllowExternal>,
) -> Result<StatusCode> {
    external::allow(&s.db, &a, &app, user, p).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Open an app: the address of its frame, and a token for Homy's page to call with.
#[utoipa::path(post, path = "/external-apps/{app}/open", tag = "external-apps",
    responses((status = 200, body = OpenedExternal), (status = 403), (status = 404)))]
async fn open_external_app(
    State(s): State<AppState>,
    a: Auth,
    Path(app): Path<String>,
) -> Result<Json<OpenedExternal>> {
    Ok(Json(external::open(&s.db, &a, &app).await?))
}

// ---------------------------------------------------------------- what apps call

/// An open app, by its own token. No other token opens these routes, and this one no other route.
pub(super) struct App(pub(super) Caller);

impl FromRequestParts<AppState> for App {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, s: &AppState) -> Result<Self> {
        let token =
            bearer(parts).ok_or_else(|| Error::Unauthorized("missing bearer token".into()))?;
        Ok(App(external::authenticate(&s.db, &token).await?))
    }
}

#[derive(Serialize, ToSchema)]
struct ExtMe {
    id: Uuid,
    name: String,
    language: Option<String>,
    time_zone: Option<String>,
    /// What the app may do for this member.
    permissions: Vec<String>,
}

/// The member who has the app open. No email address.
#[utoipa::path(get, path = "/ext/v1/me", tag = "ext", responses((status = 200, body = ExtMe)))]
async fn ext_me(State(s): State<AppState>, App(c): App) -> Result<Json<ExtMe>> {
    let p = homy_core::members::preferences(&s.db, c.auth.user_id).await?;
    let name = sqlx::query_scalar("SELECT name FROM users WHERE id = $1")
        .bind(c.auth.user_id)
        .fetch_one(&s.db)
        .await?;
    Ok(Json(ExtMe {
        id: c.auth.user_id,
        name,
        language: p.language,
        time_zone: p.time_zone,
        permissions: c.permissions().to_vec(),
    }))
}

/// A mark for each collection, which is another one once a record that the member sees changed.
#[utoipa::path(get, path = "/ext/v1/marks", tag = "ext",
    responses((status = 200, body = BTreeMap<String, String>)))]
async fn ext_marks(
    State(s): State<AppState>,
    App(c): App,
) -> Result<Json<BTreeMap<String, String>>> {
    Ok(Json(records::marks(&s.db, &c.reach()).await?))
}

/// Records of a collection, in the selected spaces.
#[utoipa::path(get, path = "/ext/v1/records/{collection}", tag = "ext", params(ListQuery),
    responses((status = 200, body = RecordPage)))]
async fn ext_records(
    State(s): State<AppState>,
    App(c): App,
    Path(collection): Path<String>,
    Query(q): Query<ListQuery>,
) -> Result<Json<RecordPage>> {
    Ok(Json(
        records::list(&s.db, &c.reach(), &collection, q).await?,
    ))
}

/// Add a record.
#[utoipa::path(post, path = "/ext/v1/records/{collection}", tag = "ext", request_body = NewRecord,
    responses((status = 201, body = Record), (status = 400), (status = 403), (status = 409)))]
async fn ext_add_record(
    State(s): State<AppState>,
    App(c): App,
    Path(collection): Path<String>,
    Json(n): Json<NewRecord>,
) -> Result<(StatusCode, Json<Record>)> {
    let r = records::create(&s.db, &c.reach(), &collection, n).await?;
    Ok((StatusCode::CREATED, Json(r)))
}

/// One record.
#[utoipa::path(get, path = "/ext/v1/records/{collection}/{id}", tag = "ext",
    responses((status = 200, body = Record), (status = 404)))]
async fn ext_record(
    State(s): State<AppState>,
    App(c): App,
    Path((collection, id)): Path<(String, Uuid)>,
) -> Result<Json<Record>> {
    Ok(Json(
        records::get(&s.db, &c.reach(), &collection, id).await?,
    ))
}

/// Change a record, from the version that was read.
#[utoipa::path(put, path = "/ext/v1/records/{collection}/{id}", tag = "ext",
    request_body = UpdateRecord,
    responses((status = 200, body = Record), (status = 403), (status = 404), (status = 409)))]
async fn ext_update_record(
    State(s): State<AppState>,
    App(c): App,
    Path((collection, id)): Path<(String, Uuid)>,
    Json(u): Json<UpdateRecord>,
) -> Result<Json<Record>> {
    Ok(Json(
        records::update(&s.db, &c.reach(), &collection, id, u).await?,
    ))
}

/// Delete a record.
#[utoipa::path(delete, path = "/ext/v1/records/{collection}/{id}", tag = "ext",
    responses((status = 204), (status = 403), (status = 404)))]
async fn ext_delete_record(
    State(s): State<AppState>,
    App(c): App,
    Path((collection, id)): Path<(String, Uuid)>,
) -> Result<StatusCode> {
    records::delete(&s.db, &c.reach(), &collection, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- the frame

/// Put before every script of a package. No content policy stops WebRTC in Chromium and WebKit; a
/// frame inside the frame has another origin, so its objects can't be borrowed.
const SHUT: &[u8] = b"for(const k of['RTCPeerConnection','webkitRTCPeerConnection','WebTransport'])delete globalThis[k];\n";

/// The policy of a frame: scripts, styles and pictures of this package only, and no network.
fn policy(host: &str, ticket: &str) -> Option<HeaderValue> {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-._:[]".contains(&b);
    if host.is_empty() || !host.bytes().all(plain) {
        return None;
    }
    // Without a scheme: the one the page came with, or better.
    let own = format!("{host}/ext-frame/{ticket}/");
    HeaderValue::from_str(&format!(
        "sandbox allow-scripts; default-src 'none'; script-src {own}; style-src {own} \
         'unsafe-inline'; img-src {own} data: blob:; font-src {own}; connect-src 'none'; \
         worker-src 'none'; frame-src 'none'; form-action 'none'; base-uri 'none'"
    ))
    .ok()
}

/// A file of an open app. The ticket in the address is all a sealed frame can show.
pub async fn frame_file(
    State(s): State<AppState>,
    Path((ticket, path)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Response> {
    let file = external::frame_file(&s.db, &ticket, &path).await?;
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    let policy = policy(host, &ticket).ok_or_else(|| Error::validation("invalid host"))?;
    let (kind, body) = match path.rsplit_once('.').map(|(_, ext)| ext) {
        Some("html") => ("text/html; charset=utf-8", file.to_vec()),
        Some("js") => ("text/javascript; charset=utf-8", [SHUT, file].concat()),
        Some("css") => ("text/css; charset=utf-8", file.to_vec()),
        Some("svg") => ("image/svg+xml", file.to_vec()),
        Some("png") => ("image/png", file.to_vec()),
        Some("woff2") => ("font/woff2", file.to_vec()),
        _ => return Err(Error::not_found("file")),
    };
    let fixed = |v| HeaderValue::from_static(v);
    Ok((
        [
            (header::CONTENT_TYPE, fixed(kind)),
            (header::CONTENT_SECURITY_POLICY, policy),
            (header::REFERRER_POLICY, fixed("no-referrer")),
            (header::X_CONTENT_TYPE_OPTIONS, fixed("nosniff")),
            // The frame has no origin, so its own scripts and fonts come from another one.
            (header::ACCESS_CONTROL_ALLOW_ORIGIN, fixed("*")),
            (header::CACHE_CONTROL, fixed("no-store")),
        ],
        body,
    )
        .into_response())
}
