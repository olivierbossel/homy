//! Request extractors.

use crate::state::AppState;
use axum::{extract::FromRequestParts, http::request::Parts};
use homy_core::{Error, apps::AppId, auth::AuthContext};
use uuid::Uuid;

/// Marks routes guests cannot use (the Inbox).
#[derive(Clone, Copy)]
pub struct NoGuests;

/// Authenticated request context. Rejects with 401/403, and 404 on a turned-off app's routes.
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
        // Routes of an app carry its id: a turned-off app answers as if it did not exist.
        if let Some(app) = parts.extensions.get::<AppId>() {
            ctx.apps.require(*app)?;
        }
        if parts.extensions.get::<NoGuests>().is_some()
            && ctx.policy.profile == homy_core::members::Profile::Guest
        {
            return Err(Error::Forbidden("guests cannot use this".into()));
        }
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

impl Auth {
    /// Whose private items this request may see.
    pub fn viewer(&self) -> homy_core::spaces::Viewer {
        homy_core::spaces::Viewer::of(&self.0)
    }
}
