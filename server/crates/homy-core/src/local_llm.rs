//! A language model on this server, as an AI provider like any other: it waits for its turn, and
//! llama.cpp answers.

use async_trait::async_trait;
use chrono::{Datelike, NaiveDate, TimeDelta};
use homy_ai::{
    AiError, AiProvider, ChatMessage, ChatReply, ChatRequest, ExtractRequest, Extracted,
    OpenAiProvider, Result, Usage,
};
use homy_models::llm::{Llm, Priority, Session};
use homy_models::{ModelError, ModelSpec};
use std::sync::Arc;
use std::time::Duration;

/// The longest one answer may take. A slow server reads a long document in minutes; a model that is
/// stuck must not keep the others waiting for ever.
const TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// Added to the assistant's instructions. Small models otherwise say they did what they didn't, ask
/// the member for ids, and take a date without a year for one of the year that ends.
const CHAT_RULES: &str = "\n\nYou can only do things by calling a tool. To add or change \
something, call the matching tool first; never say it is done before that tool has answered. When \
you need an id, look it up with a tool instead of asking the member. A date without a year is the \
next one to come: in December 2026, 15 January means 2027-01-15.";

/// The days of the week, from Monday, as members write them (lowercase).
const WEEKDAYS: [[&str; 7]; 4] = [
    [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ],
    [
        "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
    ],
    [
        "montag",
        "dienstag",
        "mittwoch",
        "donnerstag",
        "freitag",
        "samstag",
        "sonntag",
    ],
    [
        "lunedì",
        "martedì",
        "mercoledì",
        "giovedì",
        "venerdì",
        "sabato",
        "domenica",
    ],
];

/// Small models can't count days, even with a calendar in front of them: a message that names days
/// of the week gets their dates, next to the one it starts with (`[2026-12-26 Saturday, …] `, see
/// `assistant.rs`). Always the same for a message, so that llama.cpp doesn't read the conversation
/// again.
fn with_dates(text: &str) -> String {
    let today = text
        .strip_prefix('[')
        .and_then(|t| t.get(..10))
        .and_then(|d| d.parse::<NaiveDate>().ok());
    let (Some(today), Some(end)) = (today, text.find("] ")) else {
        return text.to_string();
    };
    let (head, message) = text.split_at(end);
    let mut days = String::new();
    let mut seen = Vec::new();
    for word in message.to_lowercase().split(|c: char| !c.is_alphabetic()) {
        // "Mondays" and "montags" are the same day.
        let day = WEEKDAYS.iter().find_map(|names| {
            names
                .iter()
                .position(|n| *n == word || word.strip_suffix('s') == Some(n))
        });
        let Some(day) = day.filter(|d| !seen.contains(d)) else {
            continue;
        };
        seen.push(day);
        let ahead =
            (day as i64 - today.weekday().num_days_from_monday() as i64 + 6).rem_euclid(7) + 1;
        let next = today + TimeDelta::days(ahead);
        // Seven days before the next one is today when today is that day.
        let last = next - TimeDelta::days(if ahead == 7 { 14 } else { 7 });
        days += &format!(" next {word} is {next}, last {word} was {last}.");
    }
    if days.is_empty() {
        return text.to_string();
    }
    format!(
        "{head}. In this message:{}{message}",
        days.trim_end_matches('.')
    )
}

pub struct LocalProvider {
    llm: Arc<Llm>,
    spec: ModelSpec,
    priority: Priority,
}

impl LocalProvider {
    pub fn new(llm: Arc<Llm>, spec: ModelSpec, priority: Priority) -> Self {
        Self {
            llm,
            spec,
            priority,
        }
    }

    async fn session(&self) -> Result<(Session, OpenAiProvider)> {
        let s = self
            .llm
            .session(&self.spec, self.priority)
            .await
            .map_err(|e| match e {
                ModelError::NotInstalled(_) => AiError::NotConfigured,
                e => AiError::Provider(e.to_string()),
            })?;
        let p =
            OpenAiProvider::compatible(&s.access.url, Some(s.access.key.clone()), &self.spec.id);
        Ok((s, p))
    }

    /// What `call` answers, or why the model didn't.
    async fn answer<T>(&self, call: impl Future<Output = Result<T>>) -> Result<T> {
        match tokio::time::timeout(TIMEOUT, call).await {
            Err(_) => Err(AiError::Provider(format!(
                "{} took too long to answer",
                self.spec.name
            ))),
            Ok(Err(AiError::Provider(e))) => {
                Err(AiError::Provider(self.llm.crashed().await.unwrap_or(e)))
            }
            Ok(r) => r,
        }
    }
}

#[async_trait]
impl AiProvider for LocalProvider {
    fn name(&self) -> &'static str {
        "local"
    }

    fn model(&self) -> &str {
        &self.spec.id
    }

    async fn complete(&self, system: &str, prompt: &str) -> Result<(String, Usage)> {
        let (_session, p) = self.session().await?;
        self.answer(p.complete(system, prompt)).await
    }

    async fn extract(&self, req: &ExtractRequest) -> Result<Extracted> {
        // llama.cpp holds the answer to the schema without showing it to the model, which then
        // never sees what the fields mean ("YYYY-MM-DD", "exactly one of the names").
        let req = ExtractRequest {
            system: format!(
                "{}\n\nAnswer with one JSON object that follows this JSON schema, descriptions \
                 included:\n{}",
                req.system, req.schema
            ),
            ..req.clone()
        };
        let (_session, p) = self.session().await?;
        self.answer(p.extract(&req)).await
    }

    async fn chat(&self, req: &ChatRequest<'_>) -> Result<ChatReply> {
        let system = format!("{}{CHAT_RULES}", req.system);
        let messages: Vec<ChatMessage> = req
            .messages
            .iter()
            .map(|m| match m {
                ChatMessage::User { text } => ChatMessage::User {
                    text: with_dates(text),
                },
                m => m.clone(),
            })
            .collect();
        let req = &ChatRequest {
            system: &system,
            messages: &messages,
            ..*req
        };
        let (_session, p) = self.session().await?;
        self.answer(p.chat(req)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_of_the_week_get_their_dates() {
        let on = |day: &str, text: &str| with_dates(&format!("[{day} X, Europe/Zurich] {text}"));
        assert_eq!(
            on("2026-12-26", "Dentiste [Fanny] Jeudi à 14h30"),
            "[2026-12-26 X, Europe/Zurich. In this message: next jeudi is 2026-12-31, last jeudi was \
             2026-12-24] Dentiste [Fanny] Jeudi à 14h30"
        );
        // The day itself: a week from now, and a week ago.
        let same = on("2026-12-26", "next Saturday");
        assert!(
            same.contains("next saturday is 2027-01-02, last saturday was 2026-12-19]"),
            "{same}"
        );
        for (text, date) in [
            ("am Montag", "2026-12-28"),
            ("on Fridays", "2027-01-01"),
            ("Freitags", "2027-01-01"),
            ("giovedì", "2026-12-31"),
            ("Sunday", "2026-12-27"),
        ] {
            assert!(
                on("2026-12-26", text).contains(&format!("is {date},")),
                "{text}"
            );
        }
        // Each day once.
        assert_eq!(
            on("2026-12-26", "lundi, lundi ou mardi")
                .matches("next")
                .count(),
            2
        );
        for same in [
            "hello",
            "[note] é lundi",
            "[é",
            "[2026-12-26",
            "[2026-12-26 X, UTC] milk",
        ] {
            assert_eq!(with_dates(same), same);
        }
    }
}
