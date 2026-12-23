//! Installation admins choose which providers and services members may connect, and register
//! the Google and Microsoft OAuth clients.

use super::catalog::{self, AuthKind, Service};
use super::oauth::Providers;
use crate::{Error, Result, instance, secret::ServerKey};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ConnectionOAuthClient)]
pub struct OAuthClient {
    pub client_id: String,
    /// Microsoft only: `common`, `consumers`, `organizations` or a tenant id.
    pub tenant: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProviderSetting {
    pub id: String,
    pub name: String,
    pub auth: AuthKind,
    /// What the provider can give Homy.
    pub services: Vec<Service>,
    pub enabled: bool,
    /// The services members may turn on.
    pub enabled_services: Vec<Service>,
    /// Google and Microsoft: the client registered here (the secret is never returned).
    pub client: Option<OAuthClient>,
    /// Google and Microsoft: the server's environment sets the client.
    pub client_from_env: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ConnectionSettings {
    pub providers: Vec<ProviderSetting>,
    /// The address to register with Google and Microsoft.
    pub redirect_uri: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetProvider {
    pub enabled: bool,
    pub services: Option<Vec<Service>>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetOAuthClient {
    pub client_id: String,
    pub client_secret: String,
    pub tenant: Option<String>,
}

pub async fn clients(db: &PgPool) -> Result<Vec<(String, OAuthClient)>> {
    let rows: Vec<(String, String, String)> =
        sqlx::query_as("SELECT provider, client_id, tenant FROM oauth_providers ORDER BY provider")
            .fetch_all(db)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(p, client_id, tenant)| (p, OAuthClient { client_id, tenant }))
        .collect())
}

pub async fn settings(
    db: &PgPool,
    p: &Providers,
    user_id: Uuid,
    redirect_uri: String,
) -> Result<ConnectionSettings> {
    instance::require_admin(db, user_id).await?;
    let mut clients = clients(db).await?;
    let mut providers = vec![];
    for spec in catalog::CATALOG {
        let allowed = super::allowed(db, spec.id).await?;
        let services: Vec<Service> = spec
            .services
            .iter()
            .copied()
            .filter(|s| s.ready())
            .collect();
        let enabled_services = match &allowed {
            None => services.clone(),
            Some(a) => services.iter().copied().filter(|s| a.contains(s)).collect(),
        };
        let client = clients
            .iter()
            .position(|(id, _)| id == spec.id)
            .map(|i| clients.remove(i).1);
        providers.push(ProviderSetting {
            id: spec.id.into(),
            name: spec.name.into(),
            auth: spec.auth,
            enabled: allowed.as_ref().is_none_or(|a| !a.is_empty()),
            enabled_services,
            services,
            client,
            client_from_env: match spec.id {
                "google" => p.google.is_some(),
                "microsoft" => p.microsoft.is_some(),
                _ => false,
            },
        });
    }
    Ok(ConnectionSettings {
        providers,
        redirect_uri,
    })
}

/// Turn a provider on or off, and choose its services. Existing connections keep working.
pub async fn set_provider(
    db: &PgPool,
    user_id: Uuid,
    provider: &str,
    input: SetProvider,
) -> Result<()> {
    instance::require_admin(db, user_id).await?;
    let spec = catalog::get(provider).ok_or_else(|| Error::not_found("provider"))?;
    let services: Vec<&str> = match &input.services {
        Some(s) => s
            .iter()
            .filter(|s| spec.services.contains(s))
            .map(|s| s.as_str())
            .collect(),
        None => spec.services.iter().map(|s| s.as_str()).collect(),
    };
    if input.enabled && services.is_empty() {
        return Err(Error::validation("turn on at least one service"));
    }
    sqlx::query(
        "INSERT INTO connection_providers (provider, enabled, services) VALUES ($1, $2, $3)
         ON CONFLICT (provider) DO UPDATE SET enabled = $2, services = $3, updated_at = now()",
    )
    .bind(spec.id)
    .bind(input.enabled)
    .bind(&services)
    .execute(db)
    .await?;
    Ok(())
}

fn oauth_provider(provider: &str) -> Result<&'static str> {
    match provider {
        "google" => Ok("google"),
        "microsoft" => Ok("microsoft"),
        _ => Err(Error::not_found("provider")),
    }
}

pub async fn set_client(
    db: &PgPool,
    key: &ServerKey,
    user_id: Uuid,
    provider: &str,
    input: SetOAuthClient,
) -> Result<()> {
    instance::require_admin(db, user_id).await?;
    let provider = oauth_provider(provider)?;
    let client_id = input.client_id.trim();
    let secret = input.client_secret.trim();
    if client_id.is_empty() || secret.is_empty() {
        return Err(Error::validation("the client id and secret are required"));
    }
    let tenant = input
        .tenant
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or("common");
    if !tenant
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
    {
        return Err(Error::validation("the tenant isn't valid"));
    }
    sqlx::query(
        "INSERT INTO oauth_providers (provider, client_id, client_secret, tenant)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (provider) DO UPDATE SET client_id = $2, client_secret = $3, tenant = $4,
             updated_at = now()",
    )
    .bind(provider)
    .bind(client_id)
    .bind(key.seal(secret.as_bytes()))
    .bind(tenant)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn remove_client(db: &PgPool, user_id: Uuid, provider: &str) -> Result<()> {
    instance::require_admin(db, user_id).await?;
    sqlx::query("DELETE FROM oauth_providers WHERE provider = $1")
        .bind(oauth_provider(provider)?)
        .execute(db)
        .await?;
    Ok(())
}
