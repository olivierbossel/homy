//! Homy HTTP API.

pub mod backup;
pub mod config;
pub mod discovery;
pub mod extract;
pub mod managed;
pub mod mcp;
pub mod options;
pub mod remote;
pub mod routes;
pub mod setup;
pub mod state;
pub mod trace;
#[cfg(feature = "embed-web")]
pub mod web;
pub mod worker;

use axum::{
    Json, Router,
    http::{HeaderValue, Response, header},
    routing::{any, get, post},
};
use homy_core::Error;
use state::AppState;
use std::sync::Arc;
use tower_http::{
    catch_panic::CatchPanicLayer,
    cors::{AllowHeaders, AllowMethods, CorsLayer},
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};
use utoipa::{
    Modify, OpenApi,
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
};
use utoipa_axum::{router::OpenApiRouter, routes};

#[derive(OpenApi)]
#[openapi(
    info(title = "Homy API", description = "Self-hosted household platform"),
    components(schemas(homy_core::error::ErrorBody, homy_core::error::ErrorDetail)),
    modifiers(&BearerAuth),
    security(("bearer" = []))
)]
struct ApiDoc;

struct BearerAuth;
impl Modify for BearerAuth {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "bearer",
            SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build()),
        );
    }
}

/// All API routes, relative to `/api`.
fn api_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(routes::health::health))
        .merge(routes::auth::router())
        .merge(routes::activity::router())
        .merge(routes::ai::router())
        .merge(routes::inbox::router())
        .merge(routes::apps::router())
        .merge(routes::households::router())
        .merge(routes::instance::router())
        .merge(routes::logs::router())
        .merge(routes::oauth::router())
        .merge(routes::members::router())
        .merge(routes::spaces::router())
        .merge(routes::portability::router())
        .merge(routes::digests::router())
        .merge(routes::storage::router())
        .merge(routes::files::router())
        .merge(routes::external::router())
        .merge(routes::external_data::router())
        .merge(routes::share::router())
        .merge(routes::signatures::router())
        .merge(routes::uploads::router())
        .merge(routes::assistant::router())
        .merge(routes::channels::router())
        .merge(routes::mailboxes::router())
        .merge(routes::connections::router())
        .merge(routes::remote::router())
}

fn build() -> (Router<AppState>, utoipa::openapi::OpenApi) {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .nest("/api", api_routes())
        .split_for_parts()
}

/// The OpenAPI document (also used by `homy-server openapi` to generate the TS client).
pub fn openapi() -> utoipa::openapi::OpenApi {
    build().1
}

/// Hashed build assets are immutable; everything else (index.html, API) is revalidated.
fn cache_control<B>(res: &Response<B>) -> Option<HeaderValue> {
    let is_asset = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|ct| {
            ct.starts_with("text/javascript")
                || ct.starts_with("text/css")
                || ct.starts_with("font/")
        });
    Some(HeaderValue::from_static(if is_asset {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    }))
}

async fn not_found() -> Error {
    Error::NotFound("route not found".into())
}

pub fn app(state: AppState) -> Router {
    let (router, doc) = build();
    let doc = Arc::new(doc);
    // The routes as agents run them, inside a request to /mcp.
    let platform = Arc::new(mcp::Platform::new(
        router.clone(),
        state.clone(),
        doc.clone(),
    ));

    let origins: Vec<HeaderValue> = state
        .config
        .allowed_origins
        .iter()
        .filter_map(|o| o.parse().ok())
        .collect();
    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_methods(AllowMethods::mirror_request())
        .allow_headers(AllowHeaders::mirror_request())
        .expose_headers([header::HeaderName::from_static(trace::HEADER)])
        .allow_credentials(true);

    let router = router
        .route(
            "/api/openapi.json",
            get(move || async move { Json(doc.as_ref().clone()) }),
        )
        .route(
            "/api/channels/whatsapp/{household}/webhook",
            get(routes::channels::whatsapp_verify).post(routes::channels::whatsapp_event),
        )
        .route(
            "/api/channels/whatsapp/{household}/bridge",
            // Files come base64-encoded: up to 40 MB from the bridge.
            post(routes::channels::whatsapp_bridge_event)
                .layer(axum::extract::DefaultBodyLimit::max(64 * 1024 * 1024)),
        )
        .route(
            "/api/mailboxes/oauth/callback",
            get(routes::connections::sign_in_callback),
        )
        .route(
            "/api/connections/oauth/callback",
            get(routes::connections::sign_in_callback),
        )
        .merge(
            Router::new()
                .route(
                    "/mcp",
                    get(mcp::not_here).delete(mcp::not_here).post(mcp::post),
                )
                .layer(axum::extract::DefaultBodyLimit::max(mcp::MAX_REQUEST))
                .layer(axum::Extension(platform)),
        )
        // Sign-in for AI agents: OAuth, for /mcp only.
        .merge(routes::oauth::public())
        // The files of an external app, for its sealed frame.
        .route(
            "/ext-frame/{ticket}/{*path}",
            get(routes::external::frame_file),
        )
        // CalDAV for calendar apps (Basic auth with an app password).
        .route("/.well-known/caldav", any(routes::dav::well_known))
        .route("/.well-known/carddav", any(routes::dav::well_known))
        .route("/dav/files", any(routes::dav_files::handle))
        .route("/dav/files/", any(routes::dav_files::handle))
        .route("/dav/files/{*rest}", any(routes::dav_files::handle))
        .route("/dav", any(routes::dav::handle))
        .route("/dav/", any(routes::dav::handle))
        .route("/dav/{*rest}", any(routes::dav::handle))
        .route("/api/{*rest}", any(not_found));
    let router = match state
        .config
        .web_dir
        .as_ref()
        .filter(|d| d.join("index.html").is_file())
    {
        // The web app: static files, and index.html for client-side routes.
        Some(dir) => router.fallback_service(
            ServeDir::new(dir)
                .append_index_html_on_directories(true)
                .fallback(ServeFile::new(dir.join("index.html"))),
        ),
        #[cfg(feature = "embed-web")]
        None if web::available() => router.fallback(web::serve),
        None => router.fallback(not_found),
    };
    router
        .layer(axum::middleware::from_fn(routes::oauth::never_framed))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            cache_control,
        ))
        .layer(CatchPanicLayer::custom(trace::panicked))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            trace::trace,
        ))
        .layer(cors)
        .with_state(state)
}
