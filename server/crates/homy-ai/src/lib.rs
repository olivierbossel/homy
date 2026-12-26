//! AI providers for Homy.
//!
//! Modules describe what they need as a JSON schema and call [`AiProvider::extract`]; each provider
//! enforces the schema its own way (Claude structured outputs, Ollama `format`).

mod claude;
mod ollama;
mod openai;

pub use claude::ClaudeProvider;
pub use ollama::{OllamaEmbedder, OllamaProvider};
pub use openai::{OPENAI_URL, OpenAiEmbedder, OpenAiProvider, OpenAiTranscriber};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Default Claude model.
pub const DEFAULT_CLAUDE_MODEL: &str = "claude-opus-5-5";
/// Default Ollama chat model.
pub const DEFAULT_OLLAMA_MODEL: &str = "llama3.2-vision";
/// Default Ollama embedding model.
pub const DEFAULT_OLLAMA_EMBED_MODEL: &str = "nomic-embed-text";
/// Default Ollama URL.
pub const DEFAULT_OLLAMA_URL: &str = "http://localhost:11434";
/// Default OpenAI chat model.
pub const DEFAULT_OPENAI_MODEL: &str = "gpt-5";
/// Default OpenAI embedding model.
pub const DEFAULT_OPENAI_EMBED_MODEL: &str = "text-embedding-3-small";
/// Default model for speech to text with OpenAI.
pub const DEFAULT_OPENAI_VOICE_MODEL: &str = "gpt-transcribe";
/// The name servers that copy OpenAI's API give their speech model.
pub const DEFAULT_COMPATIBLE_VOICE_MODEL: &str = "whisper-1";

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

/// A tool the model may call.
#[derive(Debug, Clone)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    /// JSON schema of the tool input (an object schema).
    pub input_schema: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub input: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolResult {
    pub id: String,
    pub name: String,
    pub content: String,
    #[serde(default)]
    pub is_error: bool,
}

/// A provider's own message content, replayed unchanged on later turns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RawContent {
    pub provider: String,
    pub content: Value,
}

/// One message of a provider-neutral conversation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "snake_case")]
pub enum ChatMessage {
    User {
        text: String,
    },
    Assistant {
        #[serde(default)]
        text: String,
        #[serde(default)]
        tool_calls: Vec<ToolCall>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<RawContent>,
    },
    Tool {
        results: Vec<ToolResult>,
    },
}

/// Tokens a call used, as the provider reports them (0 when it does not).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: i64,
    pub output_tokens: i64,
}

impl std::ops::AddAssign for Usage {
    fn add_assign(&mut self, o: Usage) {
        self.input_tokens += o.input_tokens;
        self.output_tokens += o.output_tokens;
    }
}

/// A structured extraction and what it cost.
#[derive(Debug, Clone)]
pub struct Extracted {
    pub value: Value,
    pub usage: Usage,
}

/// One model turn and what it cost.
#[derive(Debug, Clone)]
pub struct ChatReply {
    /// An `Assistant` message.
    pub message: ChatMessage,
    pub usage: Usage,
}

#[derive(Debug, Clone)]
pub struct ChatRequest<'a> {
    /// Constant across turns (keeps the prompt cache and the history append-only).
    pub system: &'a str,
    pub messages: &'a [ChatMessage],
    pub tools: &'a [ToolSpec],
}

#[async_trait]
pub trait AiProvider: Send + Sync {
    /// Provider id, e.g. `claude` or `ollama`.
    fn name(&self) -> &'static str;
    fn model(&self) -> &str;
    /// Plain text completion, and what it cost.
    async fn complete(&self, system: &str, prompt: &str) -> Result<(String, Usage)>;
    /// Structured extraction; returns a JSON value matching `req.schema`.
    async fn extract(&self, req: &ExtractRequest) -> Result<Extracted>;
    /// One model turn of a conversation with tools; returns an `Assistant` message. When it has
    /// tool calls, the caller runs them and calls again with a `Tool` message appended.
    async fn chat(&self, _req: &ChatRequest<'_>) -> Result<ChatReply> {
        Err(AiError::Unsupported("chat with tools".into()))
    }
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
