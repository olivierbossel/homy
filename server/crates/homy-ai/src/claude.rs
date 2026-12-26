use crate::{
    AiError, AiProvider, Attachment, ChatMessage, ChatReply, ChatRequest, ExtractRequest,
    Extracted, RawContent, Result, ToolCall, Usage,
};
use anthropic::types::beta::messages::{
    BetaContentBlockParam, BetaEffortLevel, BetaFallbacksParam, BetaImageBlockParam,
    BetaImageBlockParamSource, BetaJsonOutputFormat, BetaMessage, BetaMessageParam,
    BetaOutputConfig, BetaRequestDocumentBlock, BetaRequestDocumentBlockSource, BetaStopReason,
    BetaTextBlockParam, BetaThinkingConfigParam, BetaTool, BetaToolInputSchema,
    MessageCreateParams,
};
use anthropic::{CallError, Client};
use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde_json::{Value, json};

const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

/// Claude via the official Anthropic SDK (beta endpoint, for server-side refusal fallbacks).
#[derive(Clone)]
pub struct ClaudeProvider {
    client: Client,
    model: String,
}

impl ClaudeProvider {
    pub fn new(api_key: &str, model: impl Into<String>) -> Result<Self> {
        let client = Client::new(api_key).map_err(|e| AiError::Provider(e.to_string()))?;
        Ok(Self::with_client(client, model))
    }

    pub fn with_client(client: Client, model: impl Into<String>) -> Self {
        Self {
            client,
            model: model.into(),
        }
    }

    fn params(
        &self,
        system: &str,
        content: Vec<BetaContentBlockParam>,
        max_tokens: i64,
    ) -> MessageCreateParams {
        MessageCreateParams::new(
            self.model.clone(),
            [BetaMessageParam::user(content)],
            max_tokens,
        )
        .system(system)
        .add_beta(FALLBACK_BETA)
        .fallbacks(BetaFallbacksParam::Default)
    }

    async fn send(&self, params: MessageCreateParams) -> Result<BetaMessage> {
        let message = self
            .client
            .beta()
            .messages()
            .create(params)
            .await
            .map_err(map_call_error)?;
        match &message.stop_reason {
            Some(BetaStopReason::Refusal) => Err(AiError::Refused(
                message.stop_details.as_ref().map(|d| format!("{d:?}")),
            )),
            Some(BetaStopReason::MaxTokens) => Err(AiError::Truncated),
            _ => Ok(message),
        }
    }
}

fn map_call_error(e: CallError) -> AiError {
    AiError::Provider(e.to_string())
}

fn attachment_block(a: &Attachment) -> Result<BetaContentBlockParam> {
    let data = B64.encode(&a.bytes);
    let mime = a.mime.to_ascii_lowercase();
    let image = |media: &str| -> BetaContentBlockParam {
        BetaImageBlockParam::new(BetaImageBlockParamSource::base64(
            data.clone(),
            anthropic::types::beta::messages::BetaBase64ImageSourceMediaType::from_raw(media),
        ))
        .into()
    };
    match mime.as_str() {
        "image/jpeg" | "image/jpg" => Ok(image("image/jpeg")),
        "image/png" | "image/gif" | "image/webp" => Ok(image(&mime)),
        "application/pdf" => {
            Ok(BetaRequestDocumentBlock::new(BetaRequestDocumentBlockSource::base64(data)).into())
        }
        other => Err(AiError::Unsupported(format!("attachment type {other}"))),
    }
}

#[async_trait]
impl AiProvider for ClaudeProvider {
    fn name(&self) -> &'static str {
        "claude"
    }

    fn model(&self) -> &str {
        &self.model
    }

    async fn complete(&self, system: &str, prompt: &str) -> Result<(String, Usage)> {
        let params = self
            .params(system, vec![BetaTextBlockParam::new(prompt).into()], 8000)
            .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Low));
        let message = self.send(params).await?;
        Ok((message.text(), usage_of(&message)))
    }

    async fn extract(&self, req: &ExtractRequest) -> Result<Extracted> {
        let mut content = req
            .attachments
            .iter()
            .map(attachment_block)
            .collect::<Result<Vec<_>>>()?;
        content.push(BetaTextBlockParam::new(req.instructions.clone()).into());
        let params = self.params(&req.system, content, 16000).output_config(
            BetaOutputConfig::new()
                .effort(BetaEffortLevel::Medium)
                .format(BetaJsonOutputFormat::new(req.schema.clone())),
        );
        let message = self.send(params).await?;
        Ok(Extracted {
            value: crate::parse_json(&message.text())?,
            usage: usage_of(&message),
        })
    }

    async fn chat(&self, req: &ChatRequest<'_>) -> Result<ChatReply> {
        let messages = to_claude_messages(req.messages)?;
        let mut params = MessageCreateParams::new(self.model.clone(), messages, 16000)
            .system(req.system)
            .thinking(BetaThinkingConfigParam::adaptive())
            .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Medium))
            .add_beta(FALLBACK_BETA)
            .fallbacks(BetaFallbacksParam::Default);
        for t in req.tools {
            let schema = BetaToolInputSchema::try_from(t.input_schema.clone())
                .map_err(|e| AiError::InvalidOutput(format!("tool {}: {e}", t.name)))?;
            params = params
                .add_tool(BetaTool::new(t.name.clone(), schema).description(t.description.clone()));
        }
        let message = self.send(params).await?;
        let content = serde_json::to_value(&message)
            .map_err(|e| AiError::InvalidOutput(e.to_string()))?
            .get("content")
            .cloned()
            .unwrap_or(Value::Array(vec![]));
        Ok(ChatReply {
            message: from_claude_content(content),
            usage: usage_of(&message),
        })
    }
}

/// Tokens reported in a reply's `usage` (cache reads and writes count as input).
fn usage_of(message: &BetaMessage) -> Usage {
    let v = serde_json::to_value(message).unwrap_or_default();
    let n = |k: &str| v["usage"][k].as_i64().unwrap_or(0);
    Usage {
        input_tokens: n("input_tokens")
            + n("cache_read_input_tokens")
            + n("cache_creation_input_tokens"),
        output_tokens: n("output_tokens"),
    }
}

/// The assistant message for a reply's content: only the last attempt after a `fallback` block
/// (the API rejects the blocks before it), without empty text blocks.
fn from_claude_content(content: Value) -> ChatMessage {
    let blocks = content.as_array().cloned().unwrap_or_default();
    let start = blocks
        .iter()
        .rposition(|b| b["type"] == "fallback")
        .map_or(0, |i| i + 1);
    let kept: Vec<Value> = blocks[start..]
        .iter()
        .filter(|b| !(b["type"] == "text" && b["text"].as_str().is_none_or(str::is_empty)))
        .cloned()
        .collect();
    let text = kept
        .iter()
        .filter(|b| b["type"] == "text")
        .filter_map(|b| b["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    let tool_calls = kept
        .iter()
        .filter(|b| b["type"] == "tool_use")
        .map(|b| ToolCall {
            id: b["id"].as_str().unwrap_or_default().to_string(),
            name: b["name"].as_str().unwrap_or_default().to_string(),
            input: b["input"].clone(),
        })
        .collect();
    ChatMessage::Assistant {
        text,
        tool_calls,
        raw: Some(RawContent {
            provider: "claude".into(),
            content: Value::Array(kept),
        }),
    }
}

/// Wire-format messages; consecutive user-role messages are merged.
fn to_claude_json(messages: &[ChatMessage]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut push = |role: &str, blocks: Vec<Value>| {
        if blocks.is_empty() {
            return;
        }
        if let Some(last) = out.last_mut()
            && last["role"] == role
            && role == "user"
        {
            if let Some(arr) = last["content"].as_array_mut() {
                arr.extend(blocks);
            }
            return;
        }
        out.push(json!({"role": role, "content": blocks}));
    };
    for m in messages {
        match m {
            ChatMessage::User { text } => push("user", vec![json!({"type": "text", "text": text})]),
            ChatMessage::Assistant { raw: Some(raw), .. }
                if raw.provider == "claude"
                    && raw.content.as_array().is_some_and(|a| !a.is_empty()) =>
            {
                push(
                    "assistant",
                    raw.content.as_array().cloned().unwrap_or_default(),
                )
            }
            ChatMessage::Assistant {
                text, tool_calls, ..
            } => {
                let mut blocks = Vec::new();
                if !text.is_empty() {
                    blocks.push(json!({"type": "text", "text": text}));
                }
                for c in tool_calls {
                    blocks.push(
                        json!({"type": "tool_use", "id": c.id, "name": c.name, "input": c.input}),
                    );
                }
                push("assistant", blocks)
            }
            ChatMessage::Tool { results } => push(
                "user",
                results
                    .iter()
                    .map(|r| {
                        json!({
                            "type": "tool_result",
                            "tool_use_id": r.id,
                            "content": r.content,
                            "is_error": r.is_error,
                        })
                    })
                    .collect(),
            ),
        }
    }
    out
}

fn to_claude_messages(messages: &[ChatMessage]) -> Result<Vec<BetaMessageParam>> {
    to_claude_json(messages)
        .into_iter()
        .map(|m| BetaMessageParam::try_from(m).map_err(|e| AiError::InvalidOutput(e.to_string())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use anthropic::transport::mock::MockHttpClient;
    use serde_json::json;

    fn provider(api: &MockHttpClient) -> ClaudeProvider {
        ClaudeProvider::with_client(api.client(), crate::DEFAULT_CLAUDE_MODEL)
    }

    fn schema() -> Value {
        json!({
            "type": "object",
            "properties": { "total": { "type": "number" } },
            "required": ["total"],
            "additionalProperties": false
        })
    }

    #[tokio::test]
    async fn extract_sends_structured_output_with_fallbacks() {
        let api = MockHttpClient::new();
        api.push_json(200, json!(BetaMessage::mock(r#"{"total": 42.5}"#)));
        let out = provider(&api)
            .extract(&ExtractRequest {
                system: "You read invoices.".into(),
                instructions: "Extract the total.".into(),
                schema: schema(),
                attachments: vec![
                    Attachment::new(vec![1, 2, 3], "image/png"),
                    Attachment::new(vec![4, 5], "application/pdf"),
                ],
            })
            .await
            .unwrap();
        assert_eq!(out.value["total"], 42.5);

        let req = api.last_request();
        let body = req.json();
        assert_eq!(body["model"], "claude-opus-5-5");
        assert_eq!(body["fallbacks"], "default");
        assert_eq!(body["output_config"]["format"]["type"], "json_schema");
        assert_eq!(body["output_config"]["format"]["schema"], schema());
        let blocks = body["messages"][0]["content"].as_array().unwrap();
        assert_eq!(blocks[0]["type"], "image");
        assert_eq!(blocks[0]["source"]["media_type"], "image/png");
        assert_eq!(blocks[1]["type"], "document");
        assert_eq!(blocks[2]["type"], "text");
        assert!(
            req.header("anthropic-beta")
                .unwrap()
                .contains(FALLBACK_BETA)
        );
    }

    #[tokio::test]
    async fn refusal_is_an_error() {
        let api = MockHttpClient::new();
        let mut msg = json!(BetaMessage::mock("I can't help with that."));
        msg["stop_reason"] = json!("refusal");
        api.push_json(200, msg);
        let err = provider(&api).complete("s", "p").await.unwrap_err();
        assert!(matches!(err, AiError::Refused(_)), "{err:?}");
    }

    #[tokio::test]
    async fn chat_with_tools_and_replay() {
        use crate::{ToolResult, ToolSpec};
        let api = MockHttpClient::new();
        let mut reply = json!(BetaMessage::mock("ignored"));
        reply["stop_reason"] = json!("tool_use");
        reply["content"] = json!([
            {"type": "thinking", "thinking": "", "signature": "a"},
            {"type": "tool_use", "id": "t0", "name": "old", "input": {}},
            {"type": "fallback", "from": {"model": "claude-opus-5-5"}, "to": {"model": "claude-opus-5"},
             "trigger": {"type": "refusal", "category": null}},
            {"type": "thinking", "thinking": "", "signature": "sig"},
            {"type": "text", "text": ""},
            {"type": "text", "text": "Let me add that."},
            {"type": "tool_use", "id": "t1", "name": "add_shopping_items", "input": {"text": "lait"}}
        ]);
        api.push_json(200, reply);
        api.push_json(200, json!(BetaMessage::mock("Added.")));
        let p = provider(&api);
        let tools = vec![ToolSpec {
            name: "add_shopping_items".into(),
            description: "Add items".into(),
            input_schema: json!({"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"]}),
        }];
        let mut history = vec![ChatMessage::User {
            text: "add milk".into(),
        }];
        let m = p
            .chat(&ChatRequest {
                system: "sys",
                messages: &history,
                tools: &tools,
            })
            .await
            .unwrap()
            .message;
        let ChatMessage::Assistant {
            text,
            tool_calls,
            raw,
        } = &m
        else {
            panic!()
        };
        assert_eq!(text, "Let me add that.");
        assert_eq!(tool_calls.len(), 1);
        assert_eq!(tool_calls[0].id, "t1");
        assert_eq!(tool_calls[0].input["text"], "lait");
        // Only the last attempt is kept, without the empty text block.
        assert_eq!(raw.as_ref().unwrap().content.as_array().unwrap().len(), 3);

        let body = api.last_request().json();
        assert_eq!(body["thinking"]["type"], "adaptive");
        assert_eq!(body["tools"][0]["name"], "add_shopping_items");
        assert_eq!(body["system"], "sys");

        history.push(m);
        history.push(ChatMessage::Tool {
            results: vec![ToolResult {
                id: "t1".into(),
                name: "add_shopping_items".into(),
                content: "{\"added\":1}".into(),
                is_error: false,
            }],
        });
        // A user message right after tool results is merged into the same user turn.
        history.push(ChatMessage::User {
            text: "thanks".into(),
        });
        let m = p
            .chat(&ChatRequest {
                system: "sys",
                messages: &history,
                tools: &tools,
            })
            .await
            .unwrap()
            .message;
        assert!(matches!(m, ChatMessage::Assistant { ref text, .. } if text == "Added."));
        let body = api.last_request().json();
        let msgs = body["messages"].as_array().unwrap();
        assert_eq!(msgs.len(), 3);
        assert_eq!(msgs[1]["role"], "assistant");
        assert_eq!(msgs[1]["content"][0]["signature"], "sig");
        assert_eq!(msgs[2]["content"][0]["type"], "tool_result");
        assert_eq!(msgs[2]["content"][0]["tool_use_id"], "t1");
        assert_eq!(msgs[2]["content"][1]["text"], "thanks");
    }

    #[tokio::test]
    async fn unsupported_attachment() {
        let api = MockHttpClient::new();
        let err = provider(&api)
            .extract(&ExtractRequest {
                system: String::new(),
                instructions: String::new(),
                schema: schema(),
                attachments: vec![Attachment::new(vec![0], "application/zip")],
            })
            .await
            .unwrap_err();
        assert!(matches!(err, AiError::Unsupported(_)));
        assert_eq!(api.requests().len(), 0);
    }
}
