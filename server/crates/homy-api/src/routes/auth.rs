use crate::{
    extract::{Auth, SignedIn, UserAgent},
    state::AppState,
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use homy_core::{
    Error, Result,
    auth::{self, ApiToken, AuthSession, CreatedApiToken, RegisterInput},
};
use serde::Deserialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(register))
        .routes(routes!(login))
        .routes(routes!(logout))
        .routes(routes!(list_tokens, create_token))
        .routes(routes!(revoke_token))
}

/// Create an account. The first account creates a household; later ones need an invite.
#[utoipa::path(post, path = "/auth/register", tag = "auth", request_body = RegisterInput,
    responses((status = 201, body = AuthSession)))]
async fn register(
    State(s): State<AppState>,
    UserAgent(ua): UserAgent,
    Json(input): Json<RegisterInput>,
) -> Result<(StatusCode, Json<AuthSession>)> {
    let session = auth::register(
        &s.db,
        input,
        s.config.allow_signup,
        s.config.min_password,
        ua,
    )
    .await?;
    homy_core::instance::promote_listed(
        &s.db,
        session.user.id,
        &session.user.email,
        &s.config.admin_emails,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(session)))
}

#[derive(Deserialize, ToSchema)]
struct LoginInput {
    email: String,
    password: String,
}

#[utoipa::path(post, path = "/auth/login", tag = "auth", request_body = LoginInput,
    responses((status = 200, body = AuthSession)))]
async fn login(
    State(s): State<AppState>,
    UserAgent(ua): UserAgent,
    Json(input): Json<LoginInput>,
) -> Result<Json<AuthSession>> {
    let session = auth::login(&s.db, &input.email, &input.password, ua).await?;
    homy_core::instance::promote_listed(
        &s.db,
        session.user.id,
        &session.user.email,
        &s.config.admin_emails,
    )
    .await?;
    Ok(Json(session))
}

/// Revoke the current session.
#[utoipa::path(post, path = "/auth/logout", tag = "auth", responses((status = 204)))]
async fn logout(State(s): State<AppState>, a: SignedIn) -> Result<StatusCode> {
    // Works in no household too.
    let id = a
        .session_id
        .ok_or_else(|| Error::validation("API tokens are revoked via /tokens"))?;
    auth::logout(&s.db, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/tokens", tag = "auth", responses((status = 200, body = Vec<ApiToken>)))]
async fn list_tokens(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<ApiToken>>> {
    Ok(Json(auth::list_api_tokens(&s.db, &a).await?))
}

#[derive(Deserialize, ToSchema)]
struct CreateTokenInput {
    name: String,
    /// Agents using it may read logs: for owners and installation admins, signed in to the app.
    #[serde(default)]
    can_logs: bool,
}

/// Create an API token for agents and scripts. The secret is returned once.
#[utoipa::path(post, path = "/tokens", tag = "auth", request_body = CreateTokenInput,
    responses((status = 201, body = CreatedApiToken)))]
async fn create_token(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<CreateTokenInput>,
) -> Result<(StatusCode, Json<CreatedApiToken>)> {
    Ok((
        StatusCode::CREATED,
        Json(auth::create_api_token(&s.db, &a, &input.name, input.can_logs).await?),
    ))
}

#[utoipa::path(delete, path = "/tokens/{id}", tag = "auth", responses((status = 204)))]
async fn revoke_token(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    auth::revoke_api_token(&s.db, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
