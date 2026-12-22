use crate::{AiError, AiProvider, Embedder, ExtractRequest, Result};
use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde::Deserialize;
use serde_json::{Value, json};

/// A local model served by Ollama (`/api/chat`).
#[derive(Clone)]
pub struct OllamaProvider {
    http: reqwest::Client,
    url: String,
    model: String,
}

impl OllamaProvider {
    pub fn new(url: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            http: reqwest::Client::new(),
            url: url.into().trim_end_matches('/').to_string(),
            model: model.into(),
        }
    }

    async fn chat(&self, body: Value) -> Result<String> {
        #[derive(Deserialize)]
        struct Msg {
            content: String,
        }
        #[derive(Deserialize)]
        struct Resp {
            message: Msg,
            done_reason: Option<String>,
        }
        let resp = self
            .http
            .post(format!("{}/api/chat", self.url))
            .json(&body)
            .send()
            .await
            .map_err(|e| AiError::Provider(e.to_string()))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(AiError::Provider(format!("ollama {status}: {text}")));
        }
        let r: Resp = resp
            .json()
            .await
            .map_err(|e| AiError::Provider(e.to_string()))?;
        if r.done_reason.as_deref() == Some("length") {
            return Err(AiError::Truncated);
        }
        Ok(r.message.content)
    }
}

#[async_trait]
impl AiProvider for OllamaProvider {
    fn name(&self) -> &'static str {
        "ollama"
    }

    fn model(&self) -> &str {
        &self.model
    }

    async fn complete(&self, system: &str, prompt: &str) -> Result<String> {
        self.chat(json!({
            "model": self.model,
            "stream": false,
            "messages": [
                { "role": "system", "content": system },
                { "role": "user", "content": prompt },
            ],
        }))
        .await
    }

    async fn extract(&self, req: &ExtractRequest) -> Result<Value> {
        let mut images = Vec::new();
        for a in &req.attachments {
            if !a.mime.starts_with("image/") {
                return Err(AiError::Unsupported(format!(
                    "ollama cannot read {} attachments",
                    a.mime
                )));
            }
            images.push(B64.encode(&a.bytes));
        }
        let text = self
            .chat(json!({
                "model": self.model,
                "stream": false,
                "format": req.schema,
                "messages": [
                    { "role": "system", "content": req.system },
                    { "role": "user", "content": req.instructions, "images": images },
                ],
            }))
            .await?;
        crate::parse_json(&text)
    }
}

/// Embeddings served by Ollama (`/api/embed`).
#[derive(Clone)]
pub struct OllamaEmbedder {
    http: reqwest::Client,
    url: String,
    model: String,
}

impl OllamaEmbedder {
    pub fn new(url: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            http: reqwest::Client::new(),
            url: url.into().trim_end_matches('/').to_string(),
            model: model.into(),
        }
    }
}

#[async_trait]
impl Embedder for OllamaEmbedder {
    fn model(&self) -> &str {
        &self.model
    }

    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        #[derive(Deserialize)]
        struct Resp {
            embeddings: Vec<Vec<f32>>,
        }
        let resp = self
            .http
            .post(format!("{}/api/embed", self.url))
            .json(&json!({ "model": self.model, "input": texts }))
            .send()
            .await
            .map_err(|e| AiError::Provider(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(AiError::Provider(format!("ollama {}", resp.status())));
        }
        let r: Resp = resp
            .json()
            .await
            .map_err(|e| AiError::Provider(e.to_string()))?;
        Ok(r.embeddings)
    }
}
