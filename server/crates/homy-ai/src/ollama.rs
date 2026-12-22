use crate::{
    AiError, AiProvider, ChatMessage, ChatReply, ChatRequest, Embedder, ExtractRequest, Extracted,
    Result, ToolCall, Usage,
};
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

    /// POST `/api/chat`; returns the reply's `message` object and the tokens used.
    async fn post(&self, body: Value) -> Result<(Value, Usage)> {
        #[derive(Deserialize)]
        struct Resp {
            message: Value,
            done_reason: Option<String>,
            #[serde(default)]
            prompt_eval_count: i64,
            #[serde(default)]
            eval_count: i64,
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
        let usage = Usage {
            input_tokens: r.prompt_eval_count,
            output_tokens: r.eval_count,
        };
        Ok((r.message, usage))
    }

    async fn post_text(&self, body: Value) -> Result<(String, Usage)> {
        let (m, usage) = self.post(body).await?;
        Ok((m["content"].as_str().unwrap_or_default().to_string(), usage))
    }
}

/// Ollama chat messages for a conversation.
fn to_ollama_messages(system: &str, messages: &[ChatMessage]) -> Vec<Value> {
    let mut out = vec![json!({ "role": "system", "content": system })];
    for m in messages {
        match m {
            ChatMessage::User { text } => out.push(json!({ "role": "user", "content": text })),
            ChatMessage::Assistant {
                text, tool_calls, ..
            } => {
                let mut msg = json!({ "role": "assistant", "content": text });
                if !tool_calls.is_empty() {
                    msg["tool_calls"] = tool_calls
                        .iter()
                        .map(|c| json!({ "function": { "name": c.name, "arguments": c.input } }))
                        .collect();
                }
                out.push(msg);
            }
            ChatMessage::Tool { results } => {
                for r in results {
                    out.push(json!({ "role": "tool", "content": r.content, "tool_name": r.name }));
                }
            }
        }
    }
    out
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
        self.post_text(json!({
            "model": self.model,
            "stream": false,
            "messages": [
                { "role": "system", "content": system },
                { "role": "user", "content": prompt },
            ],
        }))
        .await
        .map(|(t, _)| t)
    }

    async fn extract(&self, req: &ExtractRequest) -> Result<Extracted> {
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
        let (text, usage) = self
            .post_text(json!({
                "model": self.model,
                "stream": false,
                "format": req.schema,
                "messages": [
                    { "role": "system", "content": req.system },
                    { "role": "user", "content": req.instructions, "images": images },
                ],
            }))
            .await?;
        Ok(Extracted {
            value: crate::parse_json(&text)?,
            usage,
        })
    }

    async fn chat(&self, req: &ChatRequest<'_>) -> Result<ChatReply> {
        let tools: Vec<Value> = req
            .tools
            .iter()
            .map(|t| {
                json!({
                    "type": "function",
                    "function": {
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.input_schema,
                    }
                })
            })
            .collect();
        let (msg, usage) = self
            .post(json!({
                "model": self.model,
                "stream": false,
                "messages": to_ollama_messages(req.system, req.messages),
                "tools": tools,
            }))
            .await?;
        let tool_calls = msg["tool_calls"]
            .as_array()
            .map(|calls| {
                calls
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let f = &c["function"];
                        // Some models return the arguments as a JSON string.
                        let input = match &f["arguments"] {
                            Value::String(s) => serde_json::from_str(s).unwrap_or(json!({})),
                            Value::Null => json!({}),
                            v => v.clone(),
                        };
                        ToolCall {
                            id: c["id"]
                                .as_str()
                                .map(str::to_string)
                                .unwrap_or_else(|| format!("call_{i}")),
                            name: f["name"].as_str().unwrap_or_default().to_string(),
                            input,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(ChatReply {
            message: ChatMessage::Assistant {
                text: msg["content"]
                    .as_str()
                    .unwrap_or_default()
                    .trim()
                    .to_string(),
                tool_calls,
                raw: None,
            },
            usage,
        })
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
