//! The in-app assistant and the MCP endpoint that exposes the same tools to agents.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use homy_core::{
    Result,
    assistant::{
        self, Conversation, ConversationDetail, MailEnv, SendMessage, SendResult, ToolCtx,
    },
    calendar,
};
use serde::Deserialize;
use serde_json::{Value, json};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_conversations))
        .routes(routes!(get_conversation, delete_conversation))
        .routes(routes!(send_assistant_message))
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
/// API token. The member's time zone comes from `?tz=` or the `X-Timezone` header.
pub async fn mcp_post(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<McpParams>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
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
                    "instructions": "Homy is the household's platform; the tools cover the apps the household has turned on (bills, subscriptions, budget, bank transactions, documents, calendar, contacts, shopping lists). Pass dates as YYYY-MM-DD. To file a photo or PDF (an invoice, a letter), upload it to POST /api/inbox with the same token.",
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
            let specs = match assistant::tools_for(&ctx).await {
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
