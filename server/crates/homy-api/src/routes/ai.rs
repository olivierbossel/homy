use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use homy_core::{
    Error, Result,
    ai::{
        self, AiProviderInfo, AiProviderInput, AiSettings, AiTestResult, Capability,
        CapabilityInput,
    },
    households::Role,
};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_settings))
        .routes(routes!(add_provider))
        .routes(routes!(update_provider, delete_provider))
        .routes(routes!(test_provider))
        .routes(routes!(set_capability))
        .routes(routes!(test_capability))
}

fn capability(name: &str) -> Result<Capability> {
    Capability::parse(name).ok_or_else(|| Error::not_found("capability"))
}

/// The household's AI: its providers, what each capability uses, and the server's default and
/// downloaded models. API keys are never returned.
#[utoipa::path(get, path = "/ai/settings", tag = "ai", responses((status = 200, body = AiSettings)))]
async fn get_settings(State(s): State<AppState>, a: Auth) -> Result<Json<AiSettings>> {
    Ok(Json(
        ai::get(&s.db, a.household_id, &s.config.ai, &s.models).await?,
    ))
}

/// Register a provider (admin).
#[utoipa::path(post, path = "/ai/providers", tag = "ai", request_body = AiProviderInput,
    responses((status = 201, body = AiProviderInfo)))]
async fn add_provider(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<AiProviderInput>,
) -> Result<(StatusCode, Json<AiProviderInfo>)> {
    a.require(Role::Admin)?;
    let p = ai::add_provider(&s.db, a.household_id, input, &s.config.ai).await?;
    Ok((StatusCode::CREATED, Json(p)))
}

/// Replace a provider's settings (admin). Omit `api_key` to keep it; send `""` to clear it.
#[utoipa::path(put, path = "/ai/providers/{id}", tag = "ai", request_body = AiProviderInput,
    responses((status = 200, body = AiProviderInfo)))]
async fn update_provider(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<AiProviderInput>,
) -> Result<Json<AiProviderInfo>> {
    a.require(Role::Admin)?;
    let provider = ai::update_provider(&s.db, a.household_id, id, input, &s.config.ai).await?;
    search_again(&s, a.household_id).await?;
    Ok(Json(provider))
}

/// Remove a provider (admin). What used it goes back to its default.
#[utoipa::path(delete, path = "/ai/providers/{id}", tag = "ai", responses((status = 204)))]
async fn delete_provider(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    a.require(Role::Admin)?;
    ai::delete_provider(&s.db, a.household_id, id).await?;
    search_again(&s, a.household_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Send a tiny request to a provider (admin).
#[utoipa::path(post, path = "/ai/providers/{id}/test", tag = "ai",
    responses((status = 200, body = AiTestResult)))]
async fn test_provider(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<AiTestResult>> {
    a.require(Role::Admin)?;
    Ok(Json(
        ai::test_provider(&s.db, a.household_id, id, &s.config.ai).await?,
    ))
}

/// Choose what a capability uses (admin): the server default, a provider, a model on this server,
/// the simple way without AI, or off. Faces only take local models. An installation admin may
/// choose a model that isn't on the server yet: its download starts.
#[utoipa::path(put, path = "/ai/capabilities/{capability}", tag = "ai",
    params(("capability" = Capability, Path)), request_body = CapabilityInput,
    responses((status = 200, body = AiSettings)))]
async fn set_capability(
    State(s): State<AppState>,
    a: Auth,
    Path(name): Path<String>,
    Json(input): Json<CapabilityInput>,
) -> Result<Json<AiSettings>> {
    a.require(Role::Admin)?;
    let cap = capability(&name)?;
    let model = input
        .model_id
        .clone()
        .filter(|m| s.models.ready(m).is_none());
    let can_download = homy_core::instance::require_admin(&s.db, a.user_id)
        .await
        .is_ok();
    let mut settings = ai::set_capability(
        &s.db,
        a.household_id,
        cap,
        input,
        can_download,
        &s.config.ai,
        &s.models,
    )
    .await?;
    if let Some(id) = model
        && settings
            .capabilities
            .iter()
            .any(|c| c.capability == cap && c.model_id.as_ref() == Some(&id))
    {
        match homy_core::models::download(&s.db, s.models.clone(), &s.config.ai, &id).await {
            // Already on its way.
            Ok(_) | Err(Error::Conflict(_)) => {}
            Err(e) => return Err(e),
        }
        settings = ai::get(&s.db, a.household_id, &s.config.ai, &s.models).await?;
    }
    // A new choice for photos analyses the library again with it.
    if homy_core::photos::analysis::CAPABILITIES.contains(&cap) {
        homy_core::photos::analysis::backfill(&s.db, a.household_id).await?;
    }
    // Reading with the local OCR gives stored scans their text layer.
    if cap == Capability::DocumentText
        && homy_core::documents::text_layers::local_ocr(
            &s.db,
            a.household_id,
            &s.config.ai,
            &s.models,
        )
        .await?
    {
        homy_core::documents::text_layers::backfill(&s.db, a.household_id).await?;
    }
    if cap == Capability::Embeddings {
        search_again(&s, a.household_id).await?;
    }
    Ok(Json(settings))
}

/// Another model may search documents now: make their vectors with it.
async fn search_again(s: &AppState, household_id: Uuid) -> Result<()> {
    homy_core::documents::meaning::backfill(&s.db, household_id, &s.config.ai, &s.models).await
}

/// Try what a capability uses now (admin).
#[utoipa::path(post, path = "/ai/capabilities/{capability}/test", tag = "ai",
    params(("capability" = Capability, Path)), responses((status = 200, body = AiTestResult)))]
async fn test_capability(
    State(s): State<AppState>,
    a: Auth,
    Path(name): Path<String>,
) -> Result<Json<AiTestResult>> {
    a.require(Role::Admin)?;
    let cap = capability(&name)?;
    Ok(Json(
        ai::test_capability(&s.db, a.household_id, cap, &s.config.ai, &s.models).await?,
    ))
}
