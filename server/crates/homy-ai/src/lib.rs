//! AI providers for Homy.
//!
//! Modules describe what they need as a JSON schema and call [`AiProvider::extract`]; each provider
//! enforces the schema its own way (Claude structured outputs, Ollama `format`).

mod claude;
mod ollama;

pub use claude::ClaudeProvider;
pub use ollama::{OllamaEmbedder, OllamaProvider};

use async_trait::async_trait;
use serde_json::Value;

/// Default Claude model.
pub const DEFAULT_CLAUDE_MODEL: &str = "claude-opus-5-5";
/// Default Ollama chat model.
pub const DEFAULT_OLLAMA_MODEL: &str = "llama3.2-vision";
/// Default Ollama embedding model.
pub const DEFAULT_OLLAMA_EMBED_MODEL: &str = "nomic-embed-text";
/// Default Ollama URL.
pub const DEFAULT_OLLAMA_URL: &str = "http://localhost:11434";

#[derive(Debug, thiserror::Error)]
pub enum AiError {
    #[error("AI is not configured")]
    NotConfigured,
    #[error("unsupported input: {0}")]
    Unsupported(String),
    #[error("the model declined the request{}", .0.as_deref().map(|c| format!(" ({c})")).unwrap_or_default())]
    Refused(Option<String>),
    #[error("the model output was cut off")]
    Truncated,
    #[error("invalid model output: {0}")]
    InvalidOutput(String),
    #[error("provider error: {0}")]
    Provider(String),
}

pub type Result<T> = std::result::Result<T, AiError>;

/// A file sent to the model.
#[derive(Debug, Clone)]
pub struct Attachment {
    pub bytes: Vec<u8>,
    pub mime: String,
}

impl Attachment {
    pub fn new(bytes: impl Into<Vec<u8>>, mime: impl Into<String>) -> Self {
        Self {
            bytes: bytes.into(),
            mime: mime.into(),
        }
    }
}

/// Ask the model for a JSON object matching `schema`.
#[derive(Debug, Clone)]
pub struct ExtractRequest {
    pub system: String,
    pub instructions: String,
    /// JSON schema of the expected object (must be an object schema with
    /// `additionalProperties: false` for Claude structured outputs).
    pub schema: Value,
    pub attachments: Vec<Attachment>,
}

#[async_trait]
pub trait AiProvider: Send + Sync {
    /// Provider id, e.g. `claude` or `ollama`.
    fn name(&self) -> &'static str;
    fn model(&self) -> &str;
    /// Plain text completion.
    async fn complete(&self, system: &str, prompt: &str) -> Result<String>;
    /// Structured extraction; returns a JSON value matching `req.schema`.
    async fn extract(&self, req: &ExtractRequest) -> Result<Value>;
}

#[async_trait]
pub trait Embedder: Send + Sync {
    fn model(&self) -> &str;
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>>;
}

/// Parse a JSON object from model text, tolerating a surrounding code fence.
pub(crate) fn parse_json(text: &str) -> Result<Value> {
    let t = text.trim();
    let t = t
        .strip_prefix("```json")
        .or_else(|| t.strip_prefix("```"))
        .map(|s| s.trim_end().trim_end_matches("```"))
        .unwrap_or(t)
        .trim();
    serde_json::from_str(t).map_err(|e| AiError::InvalidOutput(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_and_fenced_json() {
        assert_eq!(parse_json(r#"{"a":1}"#).unwrap()["a"], 1);
        assert_eq!(parse_json("```json\n{\"a\":2}\n```").unwrap()["a"], 2);
        assert!(parse_json("nope").is_err());
    }
}
