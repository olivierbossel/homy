//! "Sign in with Google / Microsoft" from Settings → Email: a connected-account sign-in for mail
//! (see `connections::sign_in`), kept for the app's Email page and existing clients.

use super::Monitor;
use crate::{
    Error, Result,
    auth::AuthContext,
    connections::{
        MailOptions,
        catalog::Service,
        oauth::Providers,
        sign_in::{self, StartSignIn as ConnectionSignIn},
    },
    secret::ServerKey,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

pub use crate::connections::admin::SetOAuthClient;
pub use sign_in::SignInUrl;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Google,
    Microsoft,
}

impl Provider {
    pub fn as_str(self) -> &'static str {
        match self {
            Provider::Google => "google",
            Provider::Microsoft => "microsoft",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "google" => Ok(Provider::Google),
            "microsoft" => Ok(Provider::Microsoft),
            _ => Err(Error::not_found("provider")),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OAuthClient {
    pub provider: Provider,
    pub client_id: String,
    /// Microsoft only: `common`, `consumers`, `organizations` or a tenant id.
    pub tenant: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MailSignIn {
    pub clients: Vec<OAuthClient>,
    /// The redirect URI to register with Google and Microsoft.
    pub redirect_uri: String,
}

pub async fn sign_in_settings(
    db: &PgPool,
    user_id: uuid::Uuid,
    redirect_uri: String,
) -> Result<MailSignIn> {
    crate::instance::require_admin(db, user_id).await?;
    let clients = crate::connections::admin::clients(db)
        .await?
        .into_iter()
        .filter_map(|(p, c)| {
            Some(OAuthClient {
                provider: Provider::parse(&p).ok()?,
                client_id: c.client_id,
                tenant: c.tenant,
            })
        })
        .collect();
    Ok(MailSignIn {
        clients,
        redirect_uri,
    })
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StartSignIn {
    #[serde(default)]
    pub lookback_days: i32,
    #[serde(default)]
    pub monitors: Vec<Monitor>,
}

/// Start signing in for mail; the browser comes back to `redirect_uri`.
pub async fn start(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    provider: Provider,
    redirect_uri: &str,
    input: StartSignIn,
) -> Result<SignInUrl> {
    sign_in::start(
        db,
        p,
        key,
        ctx,
        provider.as_str(),
        "mail",
        redirect_uri,
        ConnectionSignIn {
            services: vec![Service::Mail],
            mail: MailOptions {
                address: None,
                lookback_days: input.lookback_days,
                monitors: input.monitors,
            },
            ..Default::default()
        },
    )
    .await
}
