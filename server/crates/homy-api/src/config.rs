use homy_core::ai::{AiDefaults, ProviderKind};
use homy_storage::StorageConfig;
use std::{net::SocketAddr, path::PathBuf};

#[derive(Debug, Clone)]
pub struct Config {
    /// `DATABASE_URL`: an external Postgres. Unset: the built-in database in `data_dir`.
    pub database_url: Option<String>,
    /// Which database is in use (set at start).
    pub database_mode: homy_db::Mode,
    /// `HOMY_UPDATE_BACKUPS`: how many pre-update backups to keep (default 5, 0 turns them off).
    pub update_backups: usize,
    pub bind: SocketAddr,
    /// `HOMY_NAME`: what the apps call this server. Unset: the computer's name, said on the home
    /// network only.
    pub name: Option<String>,
    /// `HOMY_DISCOVERY` (default on): announce the server on the home network.
    pub discovery: bool,
    pub allowed_origins: Vec<String>,
    pub data_dir: PathBuf,
    /// Allow registration without an invite once a first user exists.
    pub allow_signup: bool,
    /// Emails made installation admins when they register or sign in (`HOMY_ADMIN_EMAILS`).
    pub admin_emails: Vec<String>,
    /// Server-wide AI defaults (households may override them).
    pub ai: AiDefaults,
    /// Where uploaded files are stored.
    pub storage: StorageConfig,
    /// `HOMY_SECRET_KEY`: seals storage credentials. Generated into the data dir when unset.
    pub secret_key: Option<String>,
    /// `HOMY_STORAGE_ROOTS`: folders on the server that admins may connect as storages.
    pub storage_roots: Vec<PathBuf>,
    /// Largest accepted upload, in bytes.
    pub max_upload_bytes: usize,
    /// Largest accepted video in Photos (`HOMY_MAX_VIDEO_MB`), in bytes.
    pub max_video_bytes: usize,
    /// Largest `.homy` archive imported (`HOMY_MAX_IMPORT_MB`), in bytes.
    pub max_import_bytes: usize,
    /// Built web app to serve at `/` (the Docker image sets it). `None`: API only.
    pub web_dir: Option<PathBuf>,
    /// Telegram Bot API and WhatsApp Graph API bases (overridable for tests).
    pub channels: homy_core::channels::Apis,
    /// `HOMY_MODEL_CATALOG`: a JSON catalog of local models replacing the built-in one.
    pub model_catalog: Option<PathBuf>,
    /// `HOMY_LLAMA_SERVER`: the operator's own `llama-server` to run language models with, instead
    /// of the one Homy downloads.
    pub llama_server: Option<PathBuf>,
    /// `HOMY_MODEL_AUTO_DOWNLOAD` (default on): download the models households use by default,
    /// so what they do works out of the box.
    pub model_auto_download: bool,
    /// `HOMY_MIN_PASSWORD_LENGTH`: the shortest password an account may register with (default
    /// 10, at least 4). Lowered only for the development data, whose passwords are short.
    pub min_password: usize,
    /// `HOMY_JOB_RETRY_SECS`: how long a failed job waits before its first retry (default 30);
    /// each next retry waits twice as long, up to an hour.
    pub job_retry: std::time::Duration,
    /// `HOMY_PUBLIC_URL` only. Use `AppState::public_url()`: an admin may set another address
    /// in Installation → Remote access.
    pub public_url: Option<String>,
    /// External calendar providers: Google and Microsoft OAuth clients
    /// (`HOMY_GOOGLE_CLIENT_ID`/`_SECRET`, `HOMY_MICROSOFT_CLIENT_ID`/`_SECRET`).
    pub calendar_providers: homy_core::calendar::providers::Providers,
    /// `HOMY_SMTP_URL` and `HOMY_SMTP_FROM`: the mail server for calendar invitations. Unset:
    /// no email is sent.
    pub mail: Option<homy_core::mail::Mailer>,
    /// Remote access defaults until an admin chooses: `HOMY_PUBLIC_URL`, `HOMY_REMOTE_TUNNEL=on`
    /// (the built-in tunnel for the apps) and `HOMY_IROH_RELAY` (`off`, or a relay URL; unset:
    /// n0's free public relays).
    pub remote: homy_core::remote::RemoteDefaults,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("missing required environment variable {0}")]
    Missing(&'static str),
    #[error("invalid value for {0}: {1}")]
    Invalid(&'static str, String),
}

impl Config {
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let database_url = get("DATABASE_URL").filter(|v| !v.trim().is_empty());
        let update_backups = match get("HOMY_UPDATE_BACKUPS") {
            Some(v) => v
                .trim()
                .parse()
                .map_err(|_| ConfigError::Invalid("HOMY_UPDATE_BACKUPS", v.clone()))?,
            None => 5,
        };
        let bind = get("HOMY_BIND")
            .unwrap_or_else(|| "0.0.0.0:8787".into())
            .parse()
            .map_err(|e: std::net::AddrParseError| {
                ConfigError::Invalid("HOMY_BIND", e.to_string())
            })?;
        let allowed_origins = get("HOMY_ALLOWED_ORIGINS")
            .unwrap_or_else(|| {
                "http://localhost:7420,tauri://localhost,http://tauri.localhost".into()
            })
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let data_dir: PathBuf = get("HOMY_DATA_DIR")
            .unwrap_or_else(|| "./data".into())
            .into();
        let allow_signup = matches!(get("HOMY_ALLOW_SIGNUP").as_deref(), Some("true" | "1"));
        let admin_emails = get("HOMY_ADMIN_EMAILS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        let mut ai = AiDefaults::default();
        if let Some(p) = get("HOMY_AI_PROVIDER") {
            ai.provider = ProviderKind::parse(&p)
                .ok_or_else(|| ConfigError::Invalid("HOMY_AI_PROVIDER", p.clone()))?;
        }
        let non_empty = |k: &str| {
            get(k)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        ai.model = non_empty("HOMY_AI_MODEL");
        ai.anthropic_api_key = non_empty("ANTHROPIC_API_KEY");
        ai.openai_api_key = non_empty("OPENAI_API_KEY");
        if let Some(url) = non_empty("HOMY_OLLAMA_URL") {
            ai.ollama_url = url;
        }
        if let Some(m) = non_empty("HOMY_EMBED_MODEL") {
            ai.embed_model = m;
        }
        let storage = match non_empty("HOMY_S3_BUCKET") {
            Some(bucket) => StorageConfig::S3 {
                bucket,
                region: non_empty("HOMY_S3_REGION"),
                endpoint: non_empty("HOMY_S3_ENDPOINT"),
                access_key_id: non_empty("HOMY_S3_ACCESS_KEY_ID"),
                secret_access_key: non_empty("HOMY_S3_SECRET_ACCESS_KEY"),
            },
            None => StorageConfig::Folder {
                path: PathBuf::from(&data_dir).join("files"),
            },
        };
        let max_upload_mb: usize = match non_empty("HOMY_MAX_UPLOAD_MB") {
            Some(v) => v
                .parse()
                .map_err(|_| ConfigError::Invalid("HOMY_MAX_UPLOAD_MB", v.clone()))?,
            None => 50,
        };
        let max_video_mb: usize = match non_empty("HOMY_MAX_VIDEO_MB") {
            Some(v) => v
                .parse()
                .map_err(|_| ConfigError::Invalid("HOMY_MAX_VIDEO_MB", v.clone()))?,
            None => 1024,
        };
        let max_import_mb: usize = match non_empty("HOMY_MAX_IMPORT_MB") {
            Some(v) => v
                .parse()
                .map_err(|_| ConfigError::Invalid("HOMY_MAX_IMPORT_MB", v.clone()))?,
            None => 20 * 1024,
        };
        let min_password: usize = match non_empty("HOMY_MIN_PASSWORD_LENGTH") {
            Some(v) => v
                .parse()
                .ok()
                .filter(|&n| n >= 4)
                .ok_or_else(|| ConfigError::Invalid("HOMY_MIN_PASSWORD_LENGTH", v.clone()))?,
            None => homy_core::auth::MIN_PASSWORD,
        };
        let job_retry_secs: u64 = match non_empty("HOMY_JOB_RETRY_SECS") {
            Some(v) => v
                .parse()
                .ok()
                .filter(|&n| n >= 1)
                .ok_or_else(|| ConfigError::Invalid("HOMY_JOB_RETRY_SECS", v.clone()))?,
            None => 30,
        };
        let calendar_providers = homy_core::calendar::providers::Providers::from_env(&get);
        let mail = homy_core::mail::Mailer::from_env(&get)
            .map_err(|e| ConfigError::Invalid("HOMY_SMTP_URL", e))?;
        Ok(Self {
            calendar_providers,
            mail,
            database_mode: if database_url.is_some() {
                homy_db::Mode::External
            } else {
                homy_db::Mode::BuiltIn
            },
            database_url,
            update_backups,
            bind,
            name: non_empty("HOMY_NAME"),
            discovery: get("HOMY_DISCOVERY").and_then(|v| crate::options::switch(&v))
                != Some(false),
            allowed_origins,
            data_dir,
            allow_signup,
            min_password,
            admin_emails,
            ai,
            storage,
            secret_key: non_empty("HOMY_SECRET_KEY"),
            storage_roots: get("HOMY_STORAGE_ROOTS")
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .collect(),
            max_upload_bytes: max_upload_mb * 1024 * 1024,
            max_video_bytes: max_video_mb.max(max_upload_mb) * 1024 * 1024,
            max_import_bytes: max_import_mb.max(max_upload_mb) * 1024 * 1024,
            web_dir: non_empty("HOMY_WEB_DIR").map(PathBuf::from),
            channels: homy_core::channels::Apis {
                telegram: non_empty("HOMY_TELEGRAM_API")
                    .unwrap_or_else(|| "https://api.telegram.org".into()),
                whatsapp: non_empty("HOMY_WHATSAPP_API")
                    .unwrap_or_else(|| "https://graph.facebook.com/v21.0".into()),
                whatsapp_bridge: match (
                    non_empty("HOMY_WA_BRIDGE_URL"),
                    non_empty("HOMY_WA_BRIDGE_SECRET"),
                ) {
                    (Some(url), Some(secret)) => {
                        Some(homy_core::channels::bridge::BridgeConfig { url, secret })
                    }
                    (Some(_), None) => return Err(ConfigError::Missing("HOMY_WA_BRIDGE_SECRET")),
                    _ => None,
                },
            },
            model_catalog: non_empty("HOMY_MODEL_CATALOG").map(PathBuf::from),
            llama_server: non_empty("HOMY_LLAMA_SERVER").map(PathBuf::from),
            model_auto_download: !matches!(
                non_empty("HOMY_MODEL_AUTO_DOWNLOAD").as_deref(),
                Some("off" | "false" | "0" | "no")
            ),
            job_retry: std::time::Duration::from_secs(job_retry_secs),
            remote: homy_core::remote::RemoteDefaults {
                public_url: non_empty("HOMY_PUBLIC_URL")
                    .map(|u| u.trim_end_matches('/').to_string()),
                tunnel_enabled: get("HOMY_REMOTE_TUNNEL").and_then(|v| crate::options::switch(&v))
                    == Some(true),
                relay_mode: match non_empty("HOMY_IROH_RELAY").as_deref() {
                    None => homy_core::remote::RelayMode::Default,
                    Some("off" | "none" | "disabled") => homy_core::remote::RelayMode::Disabled,
                    Some(_) => homy_core::remote::RelayMode::Custom,
                },
                relay_url: non_empty("HOMY_IROH_RELAY")
                    .filter(|v| !matches!(v.as_str(), "off" | "none" | "disabled")),
            },
            public_url: non_empty("HOMY_PUBLIC_URL").map(|u| u.trim_end_matches('/').to_string()),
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
    fn database_url_is_optional() {
        let c = Config::from_lookup(lookup(&[])).unwrap();
        assert!(c.database_url.is_none());
        assert_eq!(c.database_mode, homy_db::Mode::BuiltIn);
        assert_eq!(c.update_backups, 5);
        let c = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "postgres://x"),
            ("HOMY_UPDATE_BACKUPS", "0"),
        ]))
        .unwrap();
        assert_eq!(c.database_mode, homy_db::Mode::External);
        assert_eq!(c.update_backups, 0);
        assert!(Config::from_lookup(lookup(&[("HOMY_UPDATE_BACKUPS", "many")])).is_err());
    }

    #[test]
    fn applies_defaults() {
        let c = Config::from_lookup(lookup(&[("DATABASE_URL", "postgres://x")])).unwrap();
        assert_eq!(c.bind.port(), 8787);
        assert!(c.allowed_origins.contains(&"tauri://localhost".to_string()));
        assert_eq!(c.ai.provider, ProviderKind::Claude);
        assert!(c.ai.anthropic_api_key.is_none());
    }

    #[test]
    fn rejects_bad_bind() {
        let err = Config::from_lookup(lookup(&[("DATABASE_URL", "x"), ("HOMY_BIND", "nope")]))
            .unwrap_err();
        assert!(err.to_string().contains("HOMY_BIND"));
    }

    #[test]
    fn reads_ai_settings() {
        let c = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "postgres://x"),
            ("HOMY_AI_PROVIDER", "ollama"),
            ("HOMY_OLLAMA_URL", "http://gpu:11434"),
        ]))
        .unwrap();
        assert_eq!(c.ai.provider, ProviderKind::Ollama);
        assert_eq!(c.ai.ollama_url, "http://gpu:11434");
        assert!(
            Config::from_lookup(lookup(&[
                ("DATABASE_URL", "x"),
                ("HOMY_AI_PROVIDER", "gpt")
            ]))
            .is_err()
        );
    }
}
