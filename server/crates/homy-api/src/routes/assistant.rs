//! The in-app assistant. The same tools reach agents outside Homy in `crate::mcp`.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::StatusCode,
};
use homy_core::{
    Error, Result,
    ai::{self, UsageKind},
    assistant::{self, Conversation, ConversationDetail, MailEnv, SendMessage, SendResult},
    voice::{self, Heard},
};
use serde::{Deserialize, Serialize};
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
