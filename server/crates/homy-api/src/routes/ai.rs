use crate::{extract::Auth, state::AppState};
use axum::{Json, extract::State};
use homy_core::{
    Result,
    ai::{self, AiSettings, AiTestResult, UpdateAiSettings},
    households::Role,
};
use utoipa_axum::{router::OpenApiRouter, routes};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_settings, update_settings))
        .routes(routes!(test_provider))
}

/// The household's AI settings. API keys are never returned.
#[utoipa::path(get, path = "/ai/settings", tag = "ai", responses((status = 200, body = AiSettings)))]
async fn get_settings(State(s): State<AppState>, a: Auth) -> Result<Json<AiSettings>> {
    Ok(Json(ai::get(&s.db, a.household_id, &s.config.ai).await?))
}

/// Replace the household's AI settings (admin). Omit `api_key` to keep it; send `""` to clear it.
#[utoipa::path(put, path = "/ai/settings", tag = "ai", request_body = UpdateAiSettings,
    responses((status = 200, body = AiSettings)))]
async fn update_settings(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<UpdateAiSettings>,
) -> Result<Json<AiSettings>> {
    a.require(Role::Admin)?;
    Ok(Json(
        ai::update(&s.db, a.household_id, input, &s.config.ai).await?,
    ))
}

/// Send a tiny request to the configured provider (admin).
#[utoipa::path(post, path = "/ai/test", tag = "ai", responses((status = 200, body = AiTestResult)))]
async fn test_provider(State(s): State<AppState>, a: Auth) -> Result<Json<AiTestResult>> {
    a.require(Role::Admin)?;
    Ok(Json(ai::test(&s.db, a.household_id, &s.config.ai).await?))
}
