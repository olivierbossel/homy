//! Request extractors.

use crate::state::AppState;
use axum::{
    extract::{FromRequestParts, RawPathParams},
    http::request::Parts,
};
use homy_core::{Error, apps::AppId, auth::AuthContext};
use uuid::Uuid;

/// Marks routes guests cannot use (the Inbox).
#[derive(Clone, Copy)]
pub struct NoGuests;

/// The member an agent on `/mcp` acts for, on a request made inside the server: it can't come from
/// outside. Only [`Auth`] takes it, so what needs the member in person stays closed to agents.
#[derive(Clone)]
pub struct Acting(pub AuthContext);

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
        let ctx = match parts.extensions.get::<Acting>() {
            Some(Acting(ctx)) => ctx.clone(),
            None => {
                let token = bearer(parts)
                    .ok_or_else(|| Error::Unauthorized("missing bearer token".into()))?;
                let household = household_header(parts)?;
                homy_core::auth::authenticate(&state.db, &token, household).await?
            }
        };
        note_item(parts, state).await;
        // Routes of an app carry its id: a turned-off app answers as if it did not exist.
        if let Some(app) = parts.extensions.get::<AppId>() {
            homy_logs::set(|d| d.app = Some(app.as_str()));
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

/// What the request is about, for the logs: the last id in its path.
async fn note_item(parts: &mut Parts, state: &AppState) {
    let Ok(params) = RawPathParams::from_request_parts(parts, state).await else {
        return;
    };
    if let Some(id) = params.iter().filter_map(|(_, v)| v.parse().ok()).last() {
        homy_logs::set(|d| d.item_id = Some(id));
    }
}

fn household_header(parts: &Parts) -> Result<Option<Uuid>, Error> {
    parts
        .headers
        .get("x-household-id")
        .and_then(|v| v.to_str().ok())
        .map(|v| {
            v.parse::<Uuid>()
                .map_err(|_| Error::validation("invalid X-Household-Id"))
        })
        .transpose()
}

/// A signed-in user, whether or not they are in a household yet (creating or joining one).
pub struct SignedIn {
    pub user_id: Uuid,
    /// The session, when signed in with one (not an API token).
    pub session_id: Option<Uuid>,
    token: String,
    household: Option<Uuid>,
}

impl FromRequestParts<AppState> for SignedIn {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Error> {
        let token =
            bearer(parts).ok_or_else(|| Error::Unauthorized("missing bearer token".into()))?;
        let household = household_header(parts)?;
        let (session_id, user_id) = if token.starts_with(homy_core::auth::SESSION_PREFIX) {
            let (session, user) = homy_core::auth::session_user(&state.db, &token).await?;
            (Some(session), user)
        } else {
            let ctx = homy_core::auth::authenticate(&state.db, &token, household).await?;
            (None, ctx.user_id)
        };
        Ok(SignedIn {
            user_id,
            session_id,
            token,
            household,
        })
    }
}

/// An admin of the installation, in a household or not.
pub struct AdminAuth(pub SignedIn);

impl FromRequestParts<AppState> for AdminAuth {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Error> {
        let user = SignedIn::from_request_parts(parts, state).await?;
        homy_core::instance::require_admin(&state.db, user.user_id).await?;
        Ok(AdminAuth(user))
    }
}

impl SignedIn {
    /// The household this request is bound to, or `None` when the user has none.
    pub async fn context(&self, db: &sqlx::PgPool) -> Result<Option<AuthContext>, Error> {
        if self.household.is_none()
            && !sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (SELECT 1 FROM household_members WHERE user_id = $1)",
            )
            .bind(self.user_id)
            .fetch_one(db)
            .await?
        {
            return Ok(None);
        }
        homy_core::auth::authenticate(db, &self.token, self.household)
            .await
            .map(Some)
    }
}

pub(crate) fn bearer(parts: &Parts) -> Option<String> {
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

impl Auth {
    /// The spaces a total (a budget, net worth) adds up: `space` alone when named, else the ones
    /// the member selected. 404 when the member doesn't see it.
    pub async fn view_spaces(
        &self,
        db: &sqlx::PgPool,
        space: Option<homy_core::spaces::Space>,
    ) -> homy_core::Result<Vec<Uuid>> {
        self.viewer().view_spaces(db, space).await
    }

    /// The viewer narrowed to `space`, or to the spaces the member selected.
    pub async fn viewer_in(
        &self,
        db: &sqlx::PgPool,
        space: Option<homy_core::spaces::Space>,
    ) -> homy_core::Result<homy_core::spaces::Viewer> {
        let v = self.viewer();
        let spaces = v.view_spaces(db, space).await?;
        Ok(v.narrow(&spaces))
    }
}
