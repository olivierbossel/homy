//! The in-app assistant and the MCP endpoint that exposes the same tools to agents.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use homy_core::{
    Error, Result,
    ai::{self, UsageKind},
    assistant::{
        self, Conversation, ConversationDetail, MailEnv, SendMessage, SendResult, ToolCtx,
    },
    calendar,
    logs::tools::{self as log_tools, LogEnv},
    voice::{self, Heard},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// Five minutes of 16-bit WAV at 16 kHz take 9.6 MB; a little more is told it is too long.
const MAX_RECORDING: usize = 12 * 1024 * 1024;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_conversations))
        .routes(routes!(get_conversation, delete_conversation))
        .routes(routes!(send_assistant_message))
        .merge(
            OpenApiRouter::new()
                .routes(routes!(voice_status, write_down))
                .layer(DefaultBodyLimit::max(MAX_RECORDING)),
        )
}

/// The member's conversations with the assistant, most recent first.
#[utoipa::path(get, path = "/assistant/conversations", tag = "assistant",
    responses((status = 200, body = Vec<Conversation>)))]
async fn list_conversations(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Conversation>>> {
    Ok(Json(
        assistant::conversations(&s.db, a.household_id, a.user_id).await?,
    ))
}

#[utoipa::path(get, path = "/assistant/conversations/{id}", tag = "assistant",
    responses((status = 200, body = ConversationDetail)))]
async fn get_conversation(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<ConversationDetail>> {
    Ok(Json(
        assistant::conversation(&s.db, a.household_id, a.user_id, id).await?,
    ))
}

#[utoipa::path(delete, path = "/assistant/conversations/{id}", tag = "assistant",
    responses((status = 204)))]
async fn delete_conversation(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    assistant::delete_conversation(&s.db, a.household_id, a.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Send a message to the assistant. Runs tools as needed and returns the new messages.
/// 409 when AI is not set up.
#[utoipa::path(post, path = "/assistant/messages", tag = "assistant", request_body = SendMessage,
    responses((status = 200, body = SendResult)))]
async fn send_assistant_message(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<SendMessage>,
) -> Result<Json<SendResult>> {
    Ok(Json(
        assistant::send(
            &s.db,
            &s.config.ai,
            &s.models,
            &a,
            Some(MailEnv {
                stores: &s.storage,
                providers: &s.config.calendar_providers,
            }),
            input,
        )
        .await?,
    ))
}

/// Whether members can speak to Homy.
#[derive(Debug, Serialize, ToSchema)]
pub struct VoiceStatus {
    /// Something can write down what they say, now.
    pub listening: bool,
}

/// Whether the household has something that writes down what members say.
#[utoipa::path(get, path = "/assistant/voice", tag = "assistant",
    responses((status = 200, body = VoiceStatus)))]
async fn voice_status(State(s): State<AppState>, a: Auth) -> Result<Json<VoiceStatus>> {
    let allowed = ai::blocked(&s.db, a.household_id, Some(a.user_id), UsageKind::Chat)
        .await?
        .is_none();
    let listener = ai::listener(&s.db, a.household_id, &s.config.ai, &s.models).await?;
    Ok(Json(VoiceStatus {
        listening: allowed && listener.is_some(),
    }))
}

#[derive(Deserialize, IntoParams)]
pub struct VoiceParams {
    /// The member's language (`fr`), for recordings too short to tell theirs.
    lang: Option<String>,
}

/// What a member said, written down.
#[derive(Debug, Serialize, ToSchema)]
pub struct Transcript {
    /// Empty when nobody speaks in the recording.
    pub text: String,
}

/// Write down a recording (16-bit WAV at 16 kHz, or Ogg Opus; five minutes at most) for the member
/// to check and send. The recording is not kept. 409 when the household has nothing that listens, or
/// the member can't use the assistant.
#[utoipa::path(post, path = "/assistant/voice", tag = "assistant", params(VoiceParams),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"),
    responses((status = 200, body = Transcript)))]
async fn write_down(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<VoiceParams>,
    body: axum::body::Bytes,
) -> Result<Json<Transcript>> {
    if let Some(b) = ai::blocked(&s.db, a.household_id, Some(a.user_id), UsageKind::Chat).await? {
        return Err(Error::Conflict(b.message()));
    }
    let text = match voice::hear(
        &s.db,
        a.household_id,
        &s.config.ai,
        &s.models,
        body,
        p.lang.as_deref(),
    )
    .await?
    {
        Heard::Words(w) => w,
        Heard::Nothing => String::new(),
        Heard::TooLong => {
            return Err(Error::validation(
                "this recording is longer than five minutes",
            ));
        }
        Heard::Unreadable => return Err(Error::validation("this recording can't be read")),
        Heard::NotListening => {
            return Err(Error::Conflict(
                "voice is not set up for this household".into(),
            ));
        }
    };
    Ok(Json(Transcript { text }))
}

// ---------------------------------------------------------------- MCP

pub const MCP_PROTOCOL: &str = "2025-06-18";

#[derive(Deserialize)]
pub struct McpParams {
    tz: Option<String>,
}

fn rpc_result(id: Value, result: Value) -> Response {
    Json(json!({"jsonrpc": "2.0", "id": id, "result": result})).into_response()
}

fn rpc_error(id: Value, code: i64, message: &str) -> Response {
    Json(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}))
        .into_response()
}

/// `GET /mcp`: this server does not open server-initiated streams.
pub async fn mcp_get() -> StatusCode {
    StatusCode::METHOD_NOT_ALLOWED
}

/// `POST /mcp`: Model Context Protocol (streamable HTTP, JSON responses), authenticated with an
/// API token or signed in with OAuth. The member's time zone comes from `?tz=` or the `X-Timezone` header.
pub async fn mcp_post(
    State(s): State<AppState>,
    super::oauth::Agent(a): super::oauth::Agent,
    Query(p): Query<McpParams>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    homy_logs::set(|d| d.source = Some("agent"));
    if body.is_array() {
        return rpc_error(Value::Null, -32600, "batch requests are not supported");
    }
    let id = body.get("id").cloned();
    let method = body.get("method").and_then(Value::as_str).unwrap_or("");
    let Some(id) = id else {
        // A notification (e.g. notifications/initialized): accept and say nothing.
        return StatusCode::ACCEPTED.into_response();
    };
    let params = body.get("params").cloned().unwrap_or(Value::Null);
    match method {
        "initialize" => {
            let requested = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(MCP_PROTOCOL);
            let version = if requested < "2025-03-26" {
                requested
            } else {
                MCP_PROTOCOL
            };
            rpc_result(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": "homy", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": "Homy is the household's platform; the tools cover the apps the household has turned on (bills, subscriptions, budget, bank transactions, documents, calendar, contacts, shopping lists). Pass dates as YYYY-MM-DD. With an API token, file a photo or PDF (an invoice, a letter) by uploading it to POST /api/inbox. When something in Homy fails, start with logs_overview if you have it.",
                }),
            )
        }
        "ping" => rpc_result(id, json!({})),
        "tools/list" | "tools/call" => {
            let tz_name =
                p.tz.or_else(|| {
                    headers
                        .get("x-timezone")
                        .and_then(|v| v.to_str().ok())
                        .map(String::from)
                })
                .unwrap_or_else(|| "UTC".into());
            let tz = match calendar::parse_tz(&tz_name) {
                Ok(tz) => tz,
                Err(e) => return rpc_error(id, -32602, &e.to_string()),
            };
            let ctx =
                ToolCtx::of(&s.db, &s.config.ai, &s.models, &a, tz).with_mail(Some(MailEnv {
                    stores: &s.storage,
                    providers: &s.config.calendar_providers,
                }));
            // The same tools as the in-app assistant, mail included.
            let specs = async {
                let mut t = if a.rights.tools {
                    assistant::tools_for(&ctx).await?
                } else {
                    vec![]
                };
                // The logs are for agents only.
                t.extend(log_tools::tools(&s.db, &a).await?);
                Ok::<_, Error>(t)
            };
            let specs = match specs.await {
                Ok(t) => t,
                Err(e) => return rpc_error(id, -32603, &e.to_string()),
            };
            if method == "tools/list" {
                let tools: Vec<Value> = specs
                    .into_iter()
                    .map(|t| json!({"name": t.name, "description": t.description, "inputSchema": t.input_schema}))
                    .collect();
                return rpc_result(id, json!({"tools": tools}));
            }
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return rpc_error(id, -32602, "missing tool name");
            };
            if !specs.iter().any(|t| t.name == name) {
                return rpc_error(id, -32602, &format!("unknown tool: {name}"));
            }
            if log_tools::is_log_tool(name) {
                let env = LogEnv {
                    db: &s.db,
                    data_dir: &s.config.data_dir,
                };
                let input = params.get("arguments").cloned().unwrap_or(json!({}));
                let (text, failed) = match log_tools::call(&env, &a, name, input).await {
                    Ok(v) => (v.to_string(), false),
                    Err(Error::Internal(e)) => {
                        tracing::error!(error = %e, tool = %name, "log tool failed");
                        ("Error: internal error".into(), true)
                    }
                    Err(e) => (format!("Error: {e}"), true),
                };
                return rpc_result(
                    id,
                    json!({"content": [{"type": "text", "text": text}], "isError": failed}),
                );
            }
            let call = assistant::ToolCall {
                id: String::new(),
                name: name.into(),
                input: params.get("arguments").cloned().unwrap_or(json!({})),
            };
            let r = assistant::run(&ctx, &call).await;
            rpc_result(
                id,
                json!({"content": [{"type": "text", "text": r.content}], "isError": r.is_error}),
            )
        }
        _ => rpc_error(id, -32601, &format!("method not found: {method}")),
    }
}
