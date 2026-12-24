//! Remote access: the address people reach the installation at, and the built-in tunnel the
//! Homy apps use from anywhere. Unset values follow the environment.

use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

/// Which relays the tunnel uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum RelayMode {
    /// The free public relays run by n0, the makers of iroh.
    Default,
    /// The owner's own relay server (`relay_url`).
    Custom,
    /// No relay: direct connections only.
    Disabled,
}

/// Defaults from the environment, used until an admin chooses.
#[derive(Debug, Clone)]
pub struct RemoteDefaults {
    /// `HOMY_PUBLIC_URL`.
    pub public_url: Option<String>,
    /// `HOMY_REMOTE_TUNNEL=on`.
    pub tunnel_enabled: bool,
    /// `HOMY_IROH_RELAY`: unset is n0's, `off` none, a URL the owner's.
    pub relay_mode: RelayMode,
    pub relay_url: Option<String>,
}

impl Default for RemoteDefaults {
    fn default() -> Self {
        Self {
            public_url: None,
            tunnel_enabled: false,
            relay_mode: RelayMode::Default,
            relay_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RemoteSettings {
    /// `https://homy.example.org`, without a trailing slash.
    pub public_url: Option<String>,
    /// The public address comes from `HOMY_PUBLIC_URL`, not from these settings.
    pub public_url_from_env: bool,
    pub tunnel_enabled: bool,
    pub relay_mode: RelayMode,
    pub relay_url: Option<String>,
}

/// A partial change. `null` clears a value, which then follows the environment again.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateRemoteSettings {
    #[serde(default, deserialize_with = "crate::invoices::double_option")]
    #[schema(value_type = Option<String>)]
    pub public_url: Option<Option<String>>,
    pub tunnel_enabled: Option<bool>,
    pub relay_mode: Option<RelayMode>,
    #[serde(default, deserialize_with = "crate::invoices::double_option")]
    #[schema(value_type = Option<String>)]
    pub relay_url: Option<Option<String>>,
}

/// `https://host[:port]` (http only for local addresses), lower case, no path or slash.
/// A bare host gets `https://`.
pub fn normalize_public_url(input: &str) -> Result<String> {
    let input = input.trim();
    let with_scheme = if input.contains("://") {
        input.to_string()
    } else {
        format!("https://{input}")
    };
    let invalid = || Error::validation("enter an address like https://homy.example.org");
    let url = reqwest::Url::parse(&with_scheme).map_err(|_| invalid())?;
    let host = url
        .host_str()
        .filter(|h| !h.is_empty())
        .ok_or_else(invalid)?;
    let local = host == "localhost" || host.ends_with(".localhost") || host == "127.0.0.1";
    match url.scheme() {
        "https" => {}
        "http" if local => {}
        "http" => {
            return Err(Error::validation(
                "the public address must use https: browsers and phones refuse plain http away from home",
            ));
        }
        _ => return Err(invalid()),
    }
    if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
        return Err(Error::validation(
            "the public address is only a domain, without a path: Homy is served at its root",
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(invalid());
    }
    Ok(url.as_str().trim_end_matches('/').to_ascii_lowercase())
}

/// The host of a public address (`homy.example.org`), for matching TLS requests.
pub fn host_of(public_url: &str) -> Option<String> {
    reqwest::Url::parse(public_url)
        .ok()?
        .host_str()
        .map(|h| h.to_ascii_lowercase())
}

fn normalize_relay_url(input: &str) -> Result<String> {
    let url = reqwest::Url::parse(input.trim()).map_err(|_| {
        Error::validation("enter the relay's address, like https://relay.example.org")
    })?;
    if !matches!(url.scheme(), "https" | "http") || url.host_str().is_none() {
        return Err(Error::validation(
            "enter the relay's address, like https://relay.example.org",
        ));
    }
    Ok(url.as_str().to_string())
}

type Row = (
    Option<String>,
    Option<bool>,
    Option<RelayMode>,
    Option<String>,
);

pub async fn settings(db: &PgPool, defaults: &RemoteDefaults) -> Result<RemoteSettings> {
    let (public_url, tunnel_enabled, relay_mode, relay_url): Row = sqlx::query_as(
        "SELECT public_url, tunnel_enabled, relay_mode, relay_url FROM instance_settings",
    )
    .fetch_one(db)
    .await?;
    let public_url_from_env = public_url.is_none() && defaults.public_url.is_some();
    // The relay follows the environment as a pair: a mode chosen here comes with its URL.
    let (relay_mode, relay_url) = match relay_mode {
        Some(m) => (m, relay_url),
        None => (defaults.relay_mode, defaults.relay_url.clone()),
    };
    Ok(RemoteSettings {
        public_url: public_url.or_else(|| defaults.public_url.clone()),
        public_url_from_env,
        tunnel_enabled: tunnel_enabled.unwrap_or(defaults.tunnel_enabled),
        relay_mode,
        relay_url,
    })
}

pub async fn update(
    db: &PgPool,
    defaults: &RemoteDefaults,
    input: UpdateRemoteSettings,
) -> Result<RemoteSettings> {
    let current = settings(db, defaults).await?;
    let public_url = match &input.public_url {
        Some(Some(u)) if !u.trim().is_empty() => Some(Some(normalize_public_url(u)?)),
        Some(_) => Some(None),
        None => None,
    };
    let relay_url = match &input.relay_url {
        Some(Some(u)) if !u.trim().is_empty() => Some(Some(normalize_relay_url(u)?)),
        Some(_) => Some(None),
        None => None,
    };
    let mode = input.relay_mode.unwrap_or(current.relay_mode);
    let effective_relay_url = match &relay_url {
        Some(u) => u.clone(),
        None => current.relay_url.clone(),
    };
    if mode == RelayMode::Custom && effective_relay_url.is_none() {
        return Err(Error::validation("enter the address of your relay server"));
    }
    let mut tx = db.begin().await?;
    if let Some(u) = public_url {
        sqlx::query("UPDATE instance_settings SET public_url = $1")
            .bind(u)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(t) = input.tunnel_enabled {
        sqlx::query("UPDATE instance_settings SET tunnel_enabled = $1")
            .bind(t)
            .execute(&mut *tx)
            .await?;
    }
    // Changing the relay stores the mode and its URL together.
    if input.relay_mode.is_some() || relay_url.is_some() {
        sqlx::query("UPDATE instance_settings SET relay_mode = $1, relay_url = $2")
            .bind(mode)
            .bind(effective_relay_url)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    settings(db, defaults).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_urls() {
        assert_eq!(
            normalize_public_url("Homy.Example.org").unwrap(),
            "https://homy.example.org"
        );
        assert_eq!(
            normalize_public_url("https://homy.example.org/").unwrap(),
            "https://homy.example.org"
        );
        assert_eq!(
            normalize_public_url("https://homy.example.org:8443").unwrap(),
            "https://homy.example.org:8443"
        );
        assert_eq!(
            normalize_public_url("http://localhost:8787").unwrap(),
            "http://localhost:8787"
        );
        assert!(normalize_public_url("http://homy.example.org").is_err());
        assert!(normalize_public_url("https://homy.example.org/homy").is_err());
        assert!(normalize_public_url("ftp://homy.example.org").is_err());
        assert!(normalize_public_url("").is_err());
        assert_eq!(
            host_of("https://homy.example.org:8443").as_deref(),
            Some("homy.example.org")
        );
    }
}
