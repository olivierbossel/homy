//! The signatures a member keeps to sign PDFs with. Only theirs, always.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use homy_core::{
    Result,
    signatures::{self, Drawing, Signature},
};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(my_signatures, add_signature))
        .routes(routes!(delete_signature))
}

/// My signatures.
#[utoipa::path(get, path = "/me/signatures", tag = "members",
    responses((status = 200, body = Vec<Signature>)))]
async fn my_signatures(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Signature>>> {
    let key = s.storage.key();
    Ok(Json(
        signatures::list(&s.db, key, a.household_id, a.user_id).await?,
    ))
}

/// Keep a signature. At most 5.
#[utoipa::path(post, path = "/me/signatures", tag = "members", request_body = Drawing,
    responses((status = 201, body = Signature), (status = 400), (status = 409)))]
async fn add_signature(
    State(s): State<AppState>,
    a: Auth,
    Json(drawing): Json<Drawing>,
) -> Result<(StatusCode, Json<Signature>)> {
    let key = s.storage.key();
    let made = signatures::add(&s.db, key, a.household_id, a.user_id, drawing).await?;
    Ok((StatusCode::CREATED, Json(made)))
}

/// Forget a signature.
#[utoipa::path(delete, path = "/me/signatures/{id}", tag = "members",
    responses((status = 204), (status = 404)))]
async fn delete_signature(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    signatures::delete(&s.db, a.household_id, a.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
