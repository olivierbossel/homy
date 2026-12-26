//! What members say to Homy, written down: the microphone of the app, and voice messages in chat
//! apps. A recording only passes through memory: it is never stored, only the words are.

use crate::ai::{self, AiDefaults, Listener};
use crate::error::{Error, Result};
use crate::models::Models;
use bytes::Bytes;
use homy_models::audio::{self, AudioError};
use sqlx::PgPool;
use uuid::Uuid;

/// The longest recording Homy listens to.
pub const MAX_SECONDS: usize = 5 * 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    Words(String),
    /// Nobody speaks in it.
    Nothing,
    TooLong,
    /// Not a voice recording Homy can read.
    Unreadable,
    /// The household chose to write, or the model isn't here yet.
    NotListening,
}

/// Write down a recording for the household. `lang` is the member's language: a word or two alone
/// don't always tell theirs.
pub async fn hear(
    db: &PgPool,
    household_id: Uuid,
    d: &AiDefaults,
    models: &Models,
    recording: Bytes,
    lang: Option<&str>,
) -> Result<Heard> {
    let Some(listener) = ai::listener(db, household_id, d, models).await? else {
        return Ok(Heard::NotListening);
    };
    let decoded = tokio::task::spawn_blocking(move || audio::decode(&recording, MAX_SECONDS))
        .await
        .map_err(Error::internal)?;
    let samples = match decoded {
        Ok(s) => s,
        Err(AudioError::TooLong) => return Ok(Heard::TooLong),
        Err(AudioError::Unreadable) => return Ok(Heard::Unreadable),
    };
    if audio::silent(&samples) {
        return Ok(Heard::Nothing);
    }
    let words = match listener {
        Listener::Local(id) => {
            let Some(spec) = models.ready(&id) else {
                return Ok(Heard::NotListening);
            };
            models
                .runtime
                .transcribe(spec, samples, lang)
                .await
                .map_err(|e| Error::Unavailable(e.to_string()))?
        }
        Listener::Online(t) => t
            .transcribe(audio::wav(&samples))
            .await
            .map_err(ai::ai_error)?,
    };
    let words = words.trim();
    Ok(if words.is_empty() {
        Heard::Nothing
    } else {
        Heard::Words(words.to_string())
    })
}
