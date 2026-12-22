use crate::{AiError, AiProvider, Attachment, ExtractRequest, Result};
use anthropic::types::beta::messages::{
    BetaContentBlockParam, BetaEffortLevel, BetaFallbacksParam, BetaImageBlockParam,
    BetaImageBlockParamSource, BetaJsonOutputFormat, BetaMessage, BetaMessageParam,
    BetaOutputConfig, BetaRequestDocumentBlock, BetaRequestDocumentBlockSource, BetaStopReason,
    BetaTextBlockParam, MessageCreateParams,
};
use anthropic::{CallError, Client};
use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde_json::Value;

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

    async fn complete(&self, system: &str, prompt: &str) -> Result<String> {
        let params = self
            .params(system, vec![BetaTextBlockParam::new(prompt).into()], 8000)
            .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Low));
        Ok(self.send(params).await?.text())
    }

    async fn extract(&self, req: &ExtractRequest) -> Result<Value> {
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
        crate::parse_json(&self.send(params).await?.text())
    }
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
        assert_eq!(out["total"], 42.5);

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
