use std::{net::SocketAddr, path::PathBuf};

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub bind: SocketAddr,
    pub allowed_origins: Vec<String>,
    pub data_dir: PathBuf,
    /// Allow registration without an invite once a first user exists.
    pub allow_signup: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("missing required environment variable {0}")]
    Missing(&'static str),
    #[error("invalid value for {0}: {1}")]
    Invalid(&'static str, String),
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let database_url = get("DATABASE_URL").ok_or(ConfigError::Missing("DATABASE_URL"))?;
        let bind = get("HOMY_BIND")
            .unwrap_or_else(|| "0.0.0.0:8787".into())
            .parse()
            .map_err(|e: std::net::AddrParseError| {
                ConfigError::Invalid("HOMY_BIND", e.to_string())
            })?;
        let allowed_origins = get("HOMY_ALLOWED_ORIGINS")
            .unwrap_or_else(|| {
                "http://localhost:1420,tauri://localhost,http://tauri.localhost".into()
            })
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let data_dir = get("HOMY_DATA_DIR")
            .unwrap_or_else(|| "./data".into())
            .into();
        let allow_signup = matches!(get("HOMY_ALLOW_SIGNUP").as_deref(), Some("true" | "1"));
        Ok(Self {
            database_url,
            bind,
            allowed_origins,
            data_dir,
            allow_signup,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let m: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| m.get(k).cloned()
    }

    #[test]
    fn requires_database_url() {
        let err = Config::from_lookup(lookup(&[])).unwrap_err();
        assert!(err.to_string().contains("DATABASE_URL"));
    }

    #[test]
    fn applies_defaults() {
        let c = Config::from_lookup(lookup(&[("DATABASE_URL", "postgres://x")])).unwrap();
        assert_eq!(c.bind.port(), 8787);
        assert!(c.allowed_origins.contains(&"tauri://localhost".to_string()));
    }

    #[test]
    fn rejects_bad_bind() {
        let err = Config::from_lookup(lookup(&[("DATABASE_URL", "x"), ("HOMY_BIND", "nope")]))
            .unwrap_err();
        assert!(err.to_string().contains("HOMY_BIND"));
    }
}
