//! Homy HTTP API.

pub mod config;
pub mod routes;
pub mod state;

use axum::{Json, Router, http::HeaderValue, routing::get};
use homy_core::Error;
use state::AppState;
use tower_http::{
    cors::{AllowHeaders, AllowMethods, CorsLayer},
    trace::TraceLayer,
};
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(title = "Homy API", description = "Self-hosted household platform"),
    paths(routes::health::health),
    components(schemas(homy_core::error::ErrorBody, homy_core::error::ErrorDetail))
)]
pub struct ApiDoc;

pub fn openapi() -> utoipa::openapi::OpenApi {
    ApiDoc::openapi()
}

async fn not_found() -> Error {
    Error::NotFound("route not found".into())
}

async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(openapi())
}

pub fn app(state: AppState) -> Router {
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
        .allow_credentials(true);

    let api = Router::new()
        .route("/health", get(routes::health::health))
        .route("/openapi.json", get(openapi_json))
        .fallback(not_found);

    Router::new()
        .nest("/api", api)
        .fallback(not_found)
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}
