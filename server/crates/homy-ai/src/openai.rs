//! OpenAI and any server that speaks its Chat Completions API (LM Studio, vLLM, LocalAI, Mistral,
//! OpenRouter…).

use crate::{
    AiError, AiProvider, ChatMessage, ChatReply, ChatRequest, Embedder, ExtractRequest, Extracted,
    Result, ToolCall, Usage,
};
use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde::Deserialize;
use serde_json::{Value, json};

/// OpenAI's API.
pub const OPENAI_URL: &str = "https://api.openai.com/v1";

#[derive(Clone)]
pub struct OpenAiProvider {
    http: reqwest::Client,
    url: String,
    api_key: Option<String>,
    model: String,
    /// OpenAI itself: strict structured outputs and PDF input. Compatible servers get the plainer
    /// subset most of them accept.
    official: bool,
}

fn provider_err(e: impl std::fmt::Display) -> AiError {
    AiError::Provider(e.to_string())
}

async fn post(
    http: &reqwest::Client,
    url: &str,
    api_key: Option<&str>,
    path: &str,
    body: &Value,
) -> Result<Value> {
    send(http.post(format!("{url}{path}")).json(body), api_key).await
}

async fn send(mut req: reqwest::RequestBuilder, api_key: Option<&str>) -> Result<Value> {
    if let Some(k) = api_key {
        req = req.bearer_auth(k);
    }
    let resp = req.send().await.map_err(provider_err)?;
    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        let msg = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v["error"]["message"].as_str().map(str::to_string))
            .unwrap_or(text);
        return Err(AiError::Provider(format!("{status}: {msg}")));
    }
    resp.json().await.map_err(provider_err)
}

/// Speech to text through the `/audio/transcriptions` API of OpenAI and the servers that copy it.
#[derive(Clone)]
pub struct OpenAiTranscriber {
    http: reqwest::Client,
    url: String,
    api_key: Option<String>,
    model: String,
}

impl OpenAiTranscriber {
    pub fn new(url: &str, api_key: Option<String>, model: impl Into<String>) -> Self {
        Self {
            http: reqwest::Client::new(),
            url: url.trim_end_matches('/').to_string(),
            api_key: api_key.filter(|k| !k.is_empty()),
            model: model.into(),
        }
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// The words said in a WAV recording.
    pub async fn transcribe(&self, wav: Vec<u8>) -> Result<String> {
        let file = reqwest::multipart::Part::bytes(wav)
            .file_name("voice.wav")
            .mime_str("audio/wav")
            .map_err(provider_err)?;
        let form = reqwest::multipart::Form::new()
            .text("model", self.model.clone())
            .text("response_format", "json")
            .part("file", file);
        let r = send(
            self.http
                .post(format!("{}/audio/transcriptions", self.url))
                .multipart(form),
            self.api_key.as_deref(),
        )
        .await?;
        r["text"]
            .as_str()
            .map(|t| t.trim().to_string())
            .ok_or_else(|| AiError::InvalidOutput("no text in the transcription".into()))
    }
}

impl OpenAiProvider {
    /// OpenAI's own API.
    pub fn openai(api_key: impl Into<String>, model: impl Into<String>) -> Self {
        Self::build(OPENAI_URL, Some(api_key.into()), model.into(), true)
    }

    /// A server that speaks OpenAI's API at `url` (e.g. `http://localhost:1234/v1`).
    pub fn compatible(url: &str, api_key: Option<String>, model: impl Into<String>) -> Self {
        Self::build(url, api_key, model.into(), false)
    }

    fn build(url: &str, api_key: Option<String>, model: String, official: bool) -> Self {
        Self {
            http: reqwest::Client::new(),
            url: url.trim_end_matches('/').to_string(),
            api_key: api_key.filter(|k| !k.is_empty()),
            model,
            official,
        }
    }

    /// POST `/chat/completions`; returns the first choice's message and the tokens used.
    async fn complete_raw(&self, mut body: Value) -> Result<(Value, Usage)> {
        body["model"] = json!(self.model);
        let r = post(
            &self.http,
            &self.url,
            self.api_key.as_deref(),
            "/chat/completions",
            &body,
        )
        .await?;
        let usage = Usage {
            input_tokens: r["usage"]["prompt_tokens"].as_i64().unwrap_or(0),
            output_tokens: r["usage"]["completion_tokens"].as_i64().unwrap_or(0),
        };
        let choice = &r["choices"][0];
        match choice["finish_reason"].as_str() {
            Some("length") => return Err(AiError::Truncated),
            Some("content_filter") => return Err(AiError::Refused(Some("content_filter".into()))),
            _ => {}
        }
        let message = choice["message"].clone();
        if let Some(r) = message["refusal"].as_str() {
            return Err(AiError::Refused(Some(r.to_string())));
        }
        if message.is_null() {
            return Err(AiError::InvalidOutput("no choices in the reply".into()));
        }
        Ok((message, usage))
    }

    fn attachment(&self, a: &crate::Attachment) -> Result<Value> {
        let data = format!("data:{};base64,{}", a.mime, B64.encode(&a.bytes));
        if a.mime.starts_with("image/") {
            Ok(json!({ "type": "image_url", "image_url": { "url": data } }))
        } else if a.mime == "application/pdf" && self.official {
            Ok(json!({ "type": "file", "file": { "filename": "document.pdf", "file_data": data } }))
        } else {
            Err(AiError::Unsupported(format!(
                "this model cannot read {} attachments",
                a.mime
            )))
        }
    }
}

/// Chat Completions messages for a conversation.
fn to_messages(system: &str, messages: &[ChatMessage]) -> Vec<Value> {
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
                        .map(|c| {
                            json!({
                                "id": c.id,
                                "type": "function",
                                "function": { "name": c.name, "arguments": c.input.to_string() },
                            })
                        })
                        .collect();
                }
                out.push(msg);
            }
            ChatMessage::Tool { results } => {
                for r in results {
                    out.push(json!({ "role": "tool", "tool_call_id": r.id, "content": r.content }));
                }
            }
        }
    }
    out
}

#[async_trait]
impl AiProvider for OpenAiProvider {
    fn name(&self) -> &'static str {
        if self.official {
            "openai"
        } else {
            "compatible"
        }
    }

    fn model(&self) -> &str {
        &self.model
    }

    async fn complete(&self, system: &str, prompt: &str) -> Result<(String, Usage)> {
        let (m, usage) = self
            .complete_raw(json!({
                "messages": [
                    { "role": "system", "content": system },
                    { "role": "user", "content": prompt },
                ],
            }))
            .await?;
        Ok((m["content"].as_str().unwrap_or_default().to_string(), usage))
    }

    async fn extract(&self, req: &ExtractRequest) -> Result<Extracted> {
        let mut content = vec![json!({ "type": "text", "text": req.instructions })];
        for a in &req.attachments {
            content.push(self.attachment(a)?);
        }
        let format = json!({
            "type": "json_schema",
            "json_schema": { "name": "result", "schema": req.schema, "strict": self.official },
        });
        let (m, usage) = self
            .complete_raw(json!({
                "messages": [
                    { "role": "system", "content": req.system },
                    { "role": "user", "content": content },
                ],
                "response_format": format,
            }))
            .await?;
        Ok(Extracted {
            value: crate::parse_json(m["content"].as_str().unwrap_or_default())?,
            usage,
        })
    }

    async fn chat(&self, req: &ChatRequest<'_>) -> Result<ChatReply> {
        let mut body = json!({ "messages": to_messages(req.system, req.messages) });
        if !req.tools.is_empty() {
            body["tools"] = req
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
        }
        let (msg, usage) = self.complete_raw(body).await?;
        let tool_calls = msg["tool_calls"]
            .as_array()
            .map(|calls| {
                calls
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let f = &c["function"];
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

/// Embeddings from OpenAI or a compatible server (`/embeddings`).
#[derive(Clone)]
pub struct OpenAiEmbedder {
    http: reqwest::Client,
    url: String,
    api_key: Option<String>,
    model: String,
}

impl OpenAiEmbedder {
    pub fn new(url: &str, api_key: Option<String>, model: impl Into<String>) -> Self {
        Self {
            http: reqwest::Client::new(),
            url: url.trim_end_matches('/').to_string(),
            api_key: api_key.filter(|k| !k.is_empty()),
            model: model.into(),
        }
    }
}

#[async_trait]
impl Embedder for OpenAiEmbedder {
    fn model(&self) -> &str {
        &self.model
    }

    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        #[derive(Deserialize)]
        struct Item {
            index: usize,
            embedding: Vec<f32>,
        }
        #[derive(Deserialize)]
        struct Resp {
            data: Vec<Item>,
        }
        let r = post(
            &self.http,
            &self.url,
            self.api_key.as_deref(),
            "/embeddings",
            &json!({ "model": self.model, "input": texts }),
        )
        .await?;
        let mut r: Resp = serde_json::from_value(r).map_err(provider_err)?;
        r.data.sort_by_key(|i| i.index);
        Ok(r.data.into_iter().map(|i| i.embedding).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ToolResult, ToolSpec};
    use axum::{Json, Router, http::HeaderMap, routing::post as route_post};
    use std::sync::{Arc, Mutex};

    type Seen = Arc<Mutex<Vec<(Option<String>, Value)>>>;

    /// A fake server: answers `/chat/completions` with `reply` and records requests.
    async fn server(reply: Value) -> (String, Seen) {
        let seen: Seen = Arc::default();
        let s = seen.clone();
        let app = Router::new()
            .route(
                "/v1/chat/completions",
                route_post(move |h: HeaderMap, Json(body): Json<Value>| {
                    let auth = h
                        .get("authorization")
                        .map(|v| v.to_str().unwrap().to_string());
                    s.lock().unwrap().push((auth, body));
                    let reply = reply.clone();
                    async move { Json(reply) }
                }),
            )
            .route(
                "/v1/embeddings",
                route_post(|| async {
                    Json(json!({ "data": [
                        { "index": 1, "embedding": [0.0, 1.0] },
                        { "index": 0, "embedding": [1.0, 0.0] },
                    ]}))
                }),
            )
            .route(
                "/v1/audio/transcriptions",
                route_post(|h: HeaderMap, body: String| async move {
                    let form = h["content-type"].to_str().unwrap().to_string();
                    assert!(form.starts_with("multipart/form-data"), "{form}");
                    assert!(body.contains("name=\"model\"\r\n\r\nwhisper-1"), "{body}");
                    assert!(body.contains("filename=\"voice.wav\"") && body.contains("RIFF"));
                    if h.get("authorization").is_none() {
                        return Json(json!({ "nothing": 1 }));
                    }
                    Json(json!({ "text": " Add milk. " }))
                }),
            );
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/v1", l.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        (url, seen)
    }

    #[tokio::test]
    async fn writes_down_a_recording() {
        let (url, _) = server(json!({})).await;
        let t = OpenAiTranscriber::new(&url, Some("k".into()), "whisper-1");
        assert_eq!(t.transcribe(b"RIFF".to_vec()).await.unwrap(), "Add milk.");
        let t = OpenAiTranscriber::new(&url, None, "whisper-1");
        assert!(matches!(
            t.transcribe(b"RIFF".to_vec()).await,
            Err(AiError::InvalidOutput(_))
        ));
    }

    #[tokio::test]
    async fn extracts_with_a_schema_and_images() {
        let (url, seen) = server(json!({
            "choices": [{ "finish_reason": "stop",
                "message": { "role": "assistant", "content": "{\"total\": 12}" } }],
            "usage": { "prompt_tokens": 30, "completion_tokens": 5 },
        }))
        .await;
        let p = OpenAiProvider::compatible(&url, Some("k".into()), "m");
        let out = p
            .extract(&ExtractRequest {
                system: "sys".into(),
                instructions: "read".into(),
                schema: json!({ "type": "object" }),
                attachments: vec![crate::Attachment::new(vec![1, 2], "image/png")],
            })
            .await
            .unwrap();
        assert_eq!(out.value["total"], 12);
        assert_eq!(out.usage.input_tokens, 30);
        let (auth, body) = seen.lock().unwrap()[0].clone();
        assert_eq!(auth.as_deref(), Some("Bearer k"));
        assert_eq!(body["model"], "m");
        assert_eq!(body["response_format"]["type"], "json_schema");
        assert!(
            body["messages"][1]["content"][1]["image_url"]["url"]
                .as_str()
                .unwrap()
                .starts_with("data:image/png;base64,")
        );

        // Compatible servers can't read PDFs; OpenAI can.
        let pdf = ExtractRequest {
            system: String::new(),
            instructions: String::new(),
            schema: json!({}),
            attachments: vec![crate::Attachment::new(vec![1], "application/pdf")],
        };
        assert!(matches!(
            p.extract(&pdf).await,
            Err(AiError::Unsupported(_))
        ));
    }

    #[tokio::test]
    async fn chats_with_tools() {
        let (url, seen) = server(json!({
            "choices": [{ "finish_reason": "tool_calls", "message": {
                "role": "assistant", "content": null,
                "tool_calls": [{ "id": "c1", "type": "function",
                    "function": { "name": "list_bills", "arguments": "{\"due\":\"week\"}" } }] } }],
        }))
        .await;
        let p = OpenAiProvider::compatible(&url, None, "m");
        let history = vec![
            ChatMessage::User { text: "hi".into() },
            ChatMessage::Assistant {
                text: String::new(),
                tool_calls: vec![ToolCall {
                    id: "c0".into(),
                    name: "today".into(),
                    input: json!({}),
                }],
                raw: None,
            },
            ChatMessage::Tool {
                results: vec![ToolResult {
                    id: "c0".into(),
                    name: "today".into(),
                    content: "nothing".into(),
                    is_error: false,
                }],
            },
        ];
        let tools = vec![ToolSpec {
            name: "list_bills".into(),
            description: "Bills".into(),
            input_schema: json!({ "type": "object" }),
        }];
        let reply = p
            .chat(&ChatRequest {
                system: "s",
                messages: &history,
                tools: &tools,
            })
            .await
            .unwrap();
        let ChatMessage::Assistant { tool_calls, .. } = reply.message else {
            panic!()
        };
        assert_eq!(tool_calls[0].name, "list_bills");
        assert_eq!(tool_calls[0].input["due"], "week");
        let (auth, body) = seen.lock().unwrap()[0].clone();
        assert_eq!(auth, None, "no key, no header");
        assert_eq!(body["tools"][0]["function"]["name"], "list_bills");
        assert_eq!(
            body["messages"][2]["tool_calls"][0]["function"]["arguments"],
            "{}"
        );
        assert_eq!(body["messages"][3]["role"], "tool");
        assert_eq!(body["messages"][3]["tool_call_id"], "c0");
    }

    #[tokio::test]
    async fn maps_truncation_and_refusals() {
        for (reply, want) in [
            (
                json!({ "choices": [{ "finish_reason": "length", "message": {} }] }),
                "cut off",
            ),
            (
                json!({ "choices": [{ "finish_reason": "stop",
                    "message": { "content": null, "refusal": "no" } }] }),
                "declined",
            ),
        ] {
            let (url, _) = server(reply).await;
            let err = OpenAiProvider::compatible(&url, None, "m")
                .complete("s", "p")
                .await
                .unwrap_err();
            assert!(err.to_string().contains(want), "{err}");
        }
    }

    #[tokio::test]
    async fn embeds_in_input_order() {
        let (url, _) = server(json!({})).await;
        let e = OpenAiEmbedder::new(&url, None, "e");
        let v = e.embed(&["a".into(), "b".into()]).await.unwrap();
        assert_eq!(v, vec![vec![1.0, 0.0], vec![0.0, 1.0]]);
    }
}
