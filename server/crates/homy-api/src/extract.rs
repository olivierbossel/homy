//! Request extractors.

use crate::state::AppState;
use axum::{extract::FromRequestParts, http::request::Parts};
use homy_core::{Error, auth::AuthContext};
use uuid::Uuid;

/// Authenticated request context. Rejects with 401/403.
pub struct Auth(pub AuthContext);

impl std::ops::Deref for Auth {
    type Target = AuthContext;
    fn deref(&self) -> &AuthContext {
        &self.0
    }
}

impl FromRequestParts<AppState> for Auth {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Error> {
        let token =
            bearer(parts).ok_or_else(|| Error::Unauthorized("missing bearer token".into()))?;
        let household = parts
            .headers
            .get("x-household-id")
            .and_then(|v| v.to_str().ok())
            .map(|v| {
                v.parse::<Uuid>()
                    .map_err(|_| Error::validation("invalid X-Household-Id"))
            })
            .transpose()?;
        let ctx = homy_core::auth::authenticate(&state.db, &token, household).await?;
        Ok(Auth(ctx))
    }
}

fn bearer(parts: &Parts) -> Option<String> {
    let value = parts
        .headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?;
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))?;
    Some(token.trim().to_string())
}

/// The User-Agent header, if any.
pub struct UserAgent(pub Option<String>);

impl<S: Send + Sync> FromRequestParts<S> for UserAgent {
    type Rejection = std::convert::Infallible;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Ok(UserAgent(
            parts
                .headers
                .get(axum::http::header::USER_AGENT)
                .and_then(|v| v.to_str().ok())
                .map(String::from),
        ))
    }
}
