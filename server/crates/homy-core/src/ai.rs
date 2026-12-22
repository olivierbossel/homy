//! Per-household AI settings and provider resolution.

use crate::error::{Error, Result};
use homy_ai::{
    AiError, AiProvider, ClaudeProvider, DEFAULT_CLAUDE_MODEL, DEFAULT_OLLAMA_EMBED_MODEL,
    DEFAULT_OLLAMA_MODEL, DEFAULT_OLLAMA_URL, Embedder, OllamaEmbedder, OllamaProvider,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::sync::Arc;
use std::time::Instant;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    Claude,
    Ollama,
    Off,
}

impl ProviderKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "claude" | "anthropic" => Some(Self::Claude),
            "ollama" => Some(Self::Ollama),
            "off" | "none" | "disabled" => Some(Self::Off),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Ollama => "ollama",
            Self::Off => "off",
        }
    }
}

/// Server-wide defaults (from the environment), used where a household sets nothing.
#[derive(Debug, Clone)]
pub struct AiDefaults {
    pub provider: ProviderKind,
    pub model: Option<String>,
    pub anthropic_api_key: Option<String>,
    pub ollama_url: String,
    pub embed_model: String,
}

impl Default for AiDefaults {
    fn default() -> Self {
        Self {
            provider: ProviderKind::Claude,
            model: None,
            anthropic_api_key: None,
            ollama_url: DEFAULT_OLLAMA_URL.into(),
            embed_model: DEFAULT_OLLAMA_EMBED_MODEL.into(),
        }
    }
}

#[derive(Debug, Default, sqlx::FromRow)]
struct Row {
    provider: Option<String>,
    model: Option<String>,
    api_key: Option<String>,
    ollama_url: Option<String>,
    embed_model: Option<String>,
}

/// What a household has chosen (null = server default) and what is in effect.
#[derive(Debug, Serialize, ToSchema)]
pub struct AiSettings {
    pub provider: Option<ProviderKind>,
    pub model: Option<String>,
    pub ollama_url: Option<String>,
    pub embed_model: Option<String>,
    /// The household has stored its own API key (never returned).
    pub has_api_key: bool,
    /// The server has an `ANTHROPIC_API_KEY` to fall back on.
    pub server_has_api_key: bool,
    pub effective: EffectiveAi,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct EffectiveAi {
    pub provider: ProviderKind,
    pub model: String,
    pub ollama_url: String,
    pub embed_model: String,
    /// The provider has everything it needs (e.g. an API key for Claude).
    pub ready: bool,
}

/// Replace the household's settings. `api_key`: absent keeps the stored key, `""` clears it.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateAiSettings {
    pub provider: Option<ProviderKind>,
    pub model: Option<String>,
    pub ollama_url: Option<String>,
    pub embed_model: Option<String>,
    pub api_key: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AiTestResult {
    pub ok: bool,
    pub provider: ProviderKind,
    pub model: String,
    pub latency_ms: u64,
    pub error: Option<String>,
}

struct Resolved {
    effective: EffectiveAi,
    api_key: Option<String>,
}

fn blank_to_none(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn resolve(row: &Row, d: &AiDefaults) -> Resolved {
    let provider = row
        .provider
        .as_deref()
        .and_then(ProviderKind::parse)
        .unwrap_or(d.provider);
    let default_model = match provider {
        ProviderKind::Ollama => DEFAULT_OLLAMA_MODEL,
        _ => DEFAULT_CLAUDE_MODEL,
    };
    // The server default model only applies to the server default provider.
    let model = row
        .model
        .clone()
        .or_else(|| (provider == d.provider).then(|| d.model.clone()).flatten())
        .unwrap_or_else(|| default_model.into());
    let api_key = row.api_key.clone().or_else(|| d.anthropic_api_key.clone());
    let ready = match provider {
        ProviderKind::Claude => api_key.is_some(),
        ProviderKind::Ollama => true,
        ProviderKind::Off => false,
    };
    Resolved {
        effective: EffectiveAi {
            provider,
            model,
            ollama_url: row
                .ollama_url
                .clone()
                .unwrap_or_else(|| d.ollama_url.clone()),
            embed_model: row
                .embed_model
                .clone()
                .unwrap_or_else(|| d.embed_model.clone()),
            ready,
        },
        api_key,
    }
}

async fn load(db: &PgPool, household_id: Uuid) -> Result<Row> {
    Ok(sqlx::query_as::<_, Row>(
        "SELECT provider, model, api_key, ollama_url, embed_model
         FROM ai_settings WHERE household_id = $1",
    )
    .bind(household_id)
    .fetch_optional(db)
    .await?
    .unwrap_or_default())
}

pub async fn get(db: &PgPool, household_id: Uuid, d: &AiDefaults) -> Result<AiSettings> {
    let row = load(db, household_id).await?;
    let r = resolve(&row, d);
    Ok(AiSettings {
        provider: row.provider.as_deref().and_then(ProviderKind::parse),
        model: row.model,
        ollama_url: row.ollama_url,
        embed_model: row.embed_model,
        has_api_key: row.api_key.is_some(),
        server_has_api_key: d.anthropic_api_key.is_some(),
        effective: r.effective,
    })
}

pub async fn update(
    db: &PgPool,
    household_id: Uuid,
    input: UpdateAiSettings,
    d: &AiDefaults,
) -> Result<AiSettings> {
    let ollama_url = blank_to_none(input.ollama_url);
    if let Some(url) = &ollama_url
        && !(url.starts_with("http://") || url.starts_with("https://"))
    {
        return Err(Error::Validation(
            "ollama_url must be an http(s) URL".into(),
        ));
    }
    // None keeps the key; Some("") clears it.
    let (set_key, key) = match input.api_key {
        None => (false, None),
        Some(k) => (true, blank_to_none(Some(k))),
    };
    sqlx::query(
        "INSERT INTO ai_settings (household_id, provider, model, ollama_url, embed_model, api_key)
         VALUES ($1, $2, $3, $4, $5, $7)
         ON CONFLICT (household_id) DO UPDATE SET
            provider = EXCLUDED.provider, model = EXCLUDED.model,
            ollama_url = EXCLUDED.ollama_url, embed_model = EXCLUDED.embed_model,
            api_key = CASE WHEN $6 THEN EXCLUDED.api_key ELSE ai_settings.api_key END",
    )
    .bind(household_id)
    .bind(input.provider.map(ProviderKind::as_str))
    .bind(blank_to_none(input.model))
    .bind(ollama_url)
    .bind(blank_to_none(input.embed_model))
    .bind(set_key)
    .bind(key)
    .execute(db)
    .await?;
    get(db, household_id, d).await
}

fn not_configured() -> Error {
    Error::Unavailable("AI is not configured for this household".into())
}

fn build(r: &Resolved) -> Result<Arc<dyn AiProvider>> {
    let e = &r.effective;
    match e.provider {
        ProviderKind::Off => Err(not_configured()),
        ProviderKind::Claude => {
            let key = r.api_key.as_deref().ok_or_else(not_configured)?;
            Ok(Arc::new(
                ClaudeProvider::new(key, &e.model).map_err(ai_error)?,
            ))
        }
        ProviderKind::Ollama => Ok(Arc::new(OllamaProvider::new(&e.ollama_url, &e.model))),
    }
}

/// The household's AI provider, or `Unavailable` when AI is off or incomplete.
pub async fn provider(
    db: &PgPool,
    household_id: Uuid,
    d: &AiDefaults,
) -> Result<Arc<dyn AiProvider>> {
    build(&resolve(&load(db, household_id).await?, d))
}

/// The household's embedder. Embeddings run on Ollama, so they exist only when the household
/// uses Ollama; otherwise search is text-only.
pub async fn embedder(
    db: &PgPool,
    household_id: Uuid,
    d: &AiDefaults,
) -> Result<Option<Arc<dyn Embedder>>> {
    let r = resolve(&load(db, household_id).await?, d).effective;
    Ok((r.provider == ProviderKind::Ollama)
        .then(|| Arc::new(OllamaEmbedder::new(r.ollama_url, r.embed_model)) as Arc<dyn Embedder>))
}

/// The household's provider if AI is set up, `None` when it is off or incomplete.
pub async fn provider_if_ready(
    db: &PgPool,
    household_id: Uuid,
    d: &AiDefaults,
) -> Result<Option<Arc<dyn AiProvider>>> {
    let r = resolve(&load(db, household_id).await?, d);
    if !r.effective.ready {
        return Ok(None);
    }
    build(&r).map(Some)
}

/// Run a tiny completion against the household's provider.
pub async fn test(db: &PgPool, household_id: Uuid, d: &AiDefaults) -> Result<AiTestResult> {
    let r = resolve(&load(db, household_id).await?, d);
    let mut result = AiTestResult {
        ok: false,
        provider: r.effective.provider,
        model: r.effective.model.clone(),
        latency_ms: 0,
        error: None,
    };
    let p = match build(&r) {
        Ok(p) => p,
        Err(e) => {
            result.error = Some(e.to_string());
            return Ok(result);
        }
    };
    let start = Instant::now();
    match p
        .complete(
            "You are a connectivity check. Reply with the single word OK.",
            "ping",
        )
        .await
    {
        Ok(_) => result.ok = true,
        Err(e) => result.error = Some(e.to_string()),
    }
    result.latency_ms = start.elapsed().as_millis() as u64;
    Ok(result)
}

/// Map provider errors onto API errors.
pub fn ai_error(e: AiError) -> Error {
    match e {
        AiError::NotConfigured => not_configured(),
        AiError::Unsupported(m) => Error::Validation(m),
        AiError::Refused(_) | AiError::Truncated | AiError::InvalidOutput(_) => {
            Error::Unavailable(e.to_string())
        }
        AiError::Provider(m) => Error::Unavailable(format!("AI provider error: {m}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolution_prefers_household_then_defaults() {
        let d = AiDefaults {
            anthropic_api_key: Some("sk".into()),
            model: Some("claude-sonnet-5-5".into()),
            ..AiDefaults::default()
        };
        let r = resolve(&Row::default(), &d);
        assert_eq!(r.effective.provider, ProviderKind::Claude);
        assert_eq!(r.effective.model, "claude-sonnet-5-5");
        assert!(r.effective.ready);

        let row = Row {
            provider: Some("ollama".into()),
            ..Row::default()
        };
        let r = resolve(&row, &d);
        assert_eq!(r.effective.model, DEFAULT_OLLAMA_MODEL);

        let r = resolve(&Row::default(), &AiDefaults::default());
        assert_eq!(r.effective.model, DEFAULT_CLAUDE_MODEL);
        assert!(!r.effective.ready);
    }
}
