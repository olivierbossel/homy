//! Per-household AI: the providers a household registers (Claude, OpenAI, Ollama, any
//! OpenAI-compatible server), what each AI capability uses (a provider, a model downloaded to this
//! server, or nothing), provider resolution, and AI usage per member.

use crate::error::{Error, Result};
use crate::local_llm::LocalProvider;
use crate::models::{ModelStatus, Models};
use crate::secret::ServerKey;
use homy_ai::{
    AiError, AiProvider, ClaudeProvider, DEFAULT_CLAUDE_MODEL, DEFAULT_COMPATIBLE_VOICE_MODEL,
    DEFAULT_OLLAMA_EMBED_MODEL, DEFAULT_OLLAMA_MODEL, DEFAULT_OLLAMA_URL,
    DEFAULT_OPENAI_EMBED_MODEL, DEFAULT_OPENAI_MODEL, DEFAULT_OPENAI_VOICE_MODEL, Embedder,
    OPENAI_URL, OllamaEmbedder, OllamaProvider, OpenAiEmbedder, OpenAiProvider, OpenAiTranscriber,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::sync::Arc;
use std::time::Instant;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    Claude,
    Openai,
    Ollama,
    /// Any server that speaks OpenAI's API (LM Studio, vLLM, LocalAI, Mistral, OpenRouter…).
    Compatible,
    /// No provider (server default only).
    Off,
}

impl ProviderKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "claude" | "anthropic" => Some(Self::Claude),
            "openai" => Some(Self::Openai),
            "ollama" => Some(Self::Ollama),
            "compatible" | "openai-compatible" => Some(Self::Compatible),
            "off" | "none" | "disabled" => Some(Self::Off),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Openai => "openai",
            Self::Ollama => "ollama",
            Self::Compatible => "compatible",
            Self::Off => "off",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Openai => "OpenAI",
            Self::Ollama => "Ollama",
            Self::Compatible => "OpenAI-compatible",
            Self::Off => "Off",
        }
    }

    fn default_model(self) -> Option<&'static str> {
        match self {
            Self::Claude => Some(DEFAULT_CLAUDE_MODEL),
            Self::Openai => Some(DEFAULT_OPENAI_MODEL),
            Self::Ollama => Some(DEFAULT_OLLAMA_MODEL),
            Self::Compatible | Self::Off => None,
        }
    }

    fn default_embed_model(self) -> Option<&'static str> {
        match self {
            Self::Openai => Some(DEFAULT_OPENAI_EMBED_MODEL),
            Self::Ollama => Some(DEFAULT_OLLAMA_EMBED_MODEL),
            _ => None,
        }
    }

    fn needs_key(self) -> bool {
        matches!(self, Self::Claude | Self::Openai)
    }
}

/// Server-wide defaults (from the environment), used where a household chooses "server default".
#[derive(Debug, Clone)]
pub struct AiDefaults {
    pub provider: ProviderKind,
    pub model: Option<String>,
    pub anthropic_api_key: Option<String>,
    pub openai_api_key: Option<String>,
    pub ollama_url: String,
    pub embed_model: String,
    /// Seals the API keys households store. Without it, keys can't be stored.
    pub key: Option<ServerKey>,
}

impl Default for AiDefaults {
    fn default() -> Self {
        Self {
            provider: ProviderKind::Claude,
            model: None,
            anthropic_api_key: None,
            openai_api_key: None,
            ollama_url: DEFAULT_OLLAMA_URL.into(),
            embed_model: DEFAULT_OLLAMA_EMBED_MODEL.into(),
            key: None,
        }
    }
}

// ---------------------------------------------------------------- capabilities

/// Something Homy does with AI. Each one is set separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    /// What photos show: search by description, things and animals, documents among them.
    PhotoVision,
    /// Finding and recognising faces. Biometric data: local models only.
    Faces,
    /// A sentence describing each photo.
    PhotoCaptions,
    /// Finding photos that look the same, and blurry ones.
    PhotoQuality,
    /// Reading the text in scans and photos of documents (OCR).
    DocumentText,
    /// Understanding bills, documents and bank statements: what they are, amounts, dates.
    DocumentReading,
    /// Searching documents by meaning.
    Embeddings,
    /// Sorting bank transactions into categories.
    Sorting,
    /// Translating the text of documents.
    Translation,
    /// The assistant.
    Chat,
    /// Writing down what a member says to the assistant.
    Voice,
}

/// Where a capability gets its AI from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The provider the server's operator set up (from its environment).
    Default,
    /// One of the household's providers.
    Provider,
    /// A model downloaded to this server.
    Local,
    /// No AI: rules and what is already known (places, names, dates).
    Simple,
    Off,
}

impl Source {
    fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Provider => "provider",
            Self::Local => "local",
            Self::Simple => "simple",
            Self::Off => "off",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "default" => Self::Default,
            "provider" => Self::Provider,
            "local" => Self::Local,
            "simple" => Self::Simple,
            _ => Self::Off,
        }
    }
}

impl Capability {
    pub const ALL: [Capability; 11] = [
        Self::PhotoVision,
        Self::Faces,
        Self::PhotoCaptions,
        Self::PhotoQuality,
        Self::DocumentText,
        Self::DocumentReading,
        Self::Embeddings,
        Self::Sorting,
        Self::Translation,
        Self::Chat,
        Self::Voice,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::PhotoVision => "photo_vision",
            Self::Faces => "faces",
            Self::PhotoCaptions => "photo_captions",
            Self::PhotoQuality => "photo_quality",
            Self::DocumentText => "document_text",
            Self::DocumentReading => "document_reading",
            Self::Embeddings => "embeddings",
            Self::Sorting => "sorting",
            Self::Translation => "translation",
            Self::Chat => "chat",
            Self::Voice => "voice",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == s)
    }

    /// The sources this capability can use. Where the way without AI is always there (word
    /// search, rules), `simple` is what turning the AI off means, so there is no `off`.
    pub fn sources(self) -> &'static [Source] {
        use Source::*;
        match self {
            Self::PhotoVision | Self::DocumentText => &[Simple, Local, Default, Provider, Off],
            Self::Faces => &[Simple, Local, Off],
            Self::PhotoQuality => &[Simple, Local],
            Self::PhotoCaptions => &[Simple, Local, Default, Provider, Off],
            Self::Embeddings | Self::Voice => &[Simple, Local, Default, Provider],
            Self::DocumentReading | Self::Sorting => &[Simple, Local, Default, Provider],
            Self::Chat | Self::Translation => &[Local, Default, Provider, Off],
        }
    }

    /// Whether the operator's provider does it until the household chooses. Photos, scans and
    /// voices are not sent for these on their own: that takes a choice of the household.
    fn uses_server(self) -> bool {
        matches!(
            self,
            Self::DocumentReading
                | Self::Embeddings
                | Self::Sorting
                | Self::Translation
                | Self::Chat
        )
    }

    /// Whether the way without AI is good enough to stay the default next to a local model.
    fn simple_first(self) -> bool {
        self == Self::PhotoQuality
    }

    /// What it uses, until the owner chooses, when neither the operator's provider nor a local
    /// model does it (none in the catalog, still downloading, or deleted by the admin; see
    /// [`Setting::of`]).
    fn fallback(self) -> Source {
        match self {
            Self::Chat | Self::Translation => Source::Off,
            _ => Source::Simple,
        }
    }

    /// What a local model must be able to do to serve this capability.
    pub fn local(self) -> Option<homy_models::Capability> {
        match self {
            Self::PhotoVision | Self::PhotoQuality => Some(homy_models::Capability::ImageSearch),
            Self::Faces => Some(homy_models::Capability::Faces),
            Self::DocumentText => Some(homy_models::Capability::Ocr),
            Self::Embeddings => Some(homy_models::Capability::Embeddings),
            Self::Voice => Some(homy_models::Capability::Voice),
            Self::PhotoCaptions
            | Self::DocumentReading
            | Self::Sorting
            | Self::Translation
            | Self::Chat => Some(homy_models::Capability::Language),
        }
    }

    /// The online service Homy recommends for it.
    fn recommended(self) -> Option<Recommended> {
        let (kind, model) = match self {
            Self::Faces | Self::PhotoQuality => return None,
            Self::PhotoVision | Self::PhotoCaptions => {
                (ProviderKind::Openai, Some("gpt-6.1-terra"))
            }
            Self::DocumentText | Self::DocumentReading | Self::Translation => {
                (ProviderKind::Claude, Some("claude-sonnet-5-6"))
            }
            Self::Sorting => (ProviderKind::Claude, Some("claude-haiku-5-5")),
            Self::Embeddings => (ProviderKind::Openai, Some(DEFAULT_OPENAI_EMBED_MODEL)),
            Self::Chat => (ProviderKind::Claude, None),
            Self::Voice => (ProviderKind::Openai, Some(DEFAULT_OPENAI_VOICE_MODEL)),
        };
        Some(Recommended {
            kind,
            model: model.map(Into::into),
        })
    }

    /// Whether a provider of this kind can serve it.
    fn provider_ok(self, kind: ProviderKind, embed_model: Option<&str>) -> bool {
        match self {
            Self::Embeddings => {
                kind != ProviderKind::Claude
                    && (embed_model.is_some() || kind.default_embed_model().is_some())
            }
            // The others don't listen.
            Self::Voice => matches!(kind, ProviderKind::Openai | ProviderKind::Compatible),
            _ => kind != ProviderKind::Off,
        }
    }
}

// ---------------------------------------------------------------- connections

/// Everything needed to reach a provider.
#[derive(Debug, Clone)]
struct Conn {
    kind: ProviderKind,
    model: String,
    embed_model: Option<String>,
    url: Option<String>,
    api_key: Option<String>,
}

fn not_configured() -> Error {
    Error::Unavailable("AI is not configured for this household".into())
}

impl Conn {
    fn ready(&self) -> bool {
        match self.kind {
            ProviderKind::Claude | ProviderKind::Openai => self.api_key.is_some(),
            ProviderKind::Ollama => true,
            ProviderKind::Compatible => self.url.is_some(),
            ProviderKind::Off => false,
        }
    }

    fn chat(&self) -> Result<Arc<dyn AiProvider>> {
        if !self.ready() {
            return Err(not_configured());
        }
        let key = self.api_key.clone();
        let provider: Arc<dyn AiProvider> = match self.kind {
            ProviderKind::Off => return Err(not_configured()),
            ProviderKind::Claude => Arc::new(
                ClaudeProvider::new(key.as_deref().unwrap_or_default(), &self.model)
                    .map_err(ai_error)?,
            ),
            ProviderKind::Openai => match &self.url {
                Some(url) => Arc::new(OpenAiProvider::compatible(url, key, &self.model)),
                None => Arc::new(OpenAiProvider::openai(key.unwrap_or_default(), &self.model)),
            },
            ProviderKind::Ollama => Arc::new(OllamaProvider::new(
                self.url.as_deref().unwrap_or(DEFAULT_OLLAMA_URL),
                &self.model,
            )),
            ProviderKind::Compatible => Arc::new(OpenAiProvider::compatible(
                self.url.as_deref().unwrap_or_default(),
                key,
                &self.model,
            )),
        };
        Ok(Arc::new(Logged(provider)))
    }

    /// The model that listens is not the one that answers: `model`, or the service's usual one.
    fn listening(mut self, model: Option<String>) -> Self {
        self.model = model.unwrap_or_else(|| {
            match self.kind {
                ProviderKind::Openai => DEFAULT_OPENAI_VOICE_MODEL,
                _ => DEFAULT_COMPATIBLE_VOICE_MODEL,
            }
            .into()
        });
        self
    }

    fn transcriber(&self) -> Option<OpenAiTranscriber> {
        (self.ready() && Capability::Voice.provider_ok(self.kind, None)).then(|| {
            OpenAiTranscriber::new(
                self.url.as_deref().unwrap_or(OPENAI_URL),
                self.api_key.clone(),
                &self.model,
            )
        })
    }

    /// The model it embeds documents with, when it can.
    fn embed_model_name(&self) -> Option<String> {
        if !self.ready() || matches!(self.kind, ProviderKind::Claude | ProviderKind::Off) {
            return None;
        }
        self.embed_model
            .clone()
            .or_else(|| self.kind.default_embed_model().map(str::to_string))
    }

    fn embedder(&self) -> Option<Arc<dyn Embedder>> {
        let model = self.embed_model_name()?;
        Some(match self.kind {
            ProviderKind::Ollama => Arc::new(OllamaEmbedder::new(
                self.url.as_deref().unwrap_or(DEFAULT_OLLAMA_URL),
                model,
            )),
            ProviderKind::Openai | ProviderKind::Compatible => Arc::new(OpenAiEmbedder::new(
                self.url.as_deref().unwrap_or(OPENAI_URL),
                self.api_key.clone(),
                model,
            )),
            ProviderKind::Claude | ProviderKind::Off => return None,
        })
    }
}

/// The server's default provider.
fn server_conn(d: &AiDefaults) -> Conn {
    let kind = d.provider;
    Conn {
        kind,
        model: d
            .model
            .clone()
            .or_else(|| kind.default_model().map(str::to_string))
            .unwrap_or_default(),
        embed_model: (kind == ProviderKind::Ollama).then(|| d.embed_model.clone()),
        url: (kind == ProviderKind::Ollama).then(|| d.ollama_url.clone()),
        api_key: match kind {
            ProviderKind::Claude => d.anthropic_api_key.clone(),
            ProviderKind::Openai => d.openai_api_key.clone(),
            _ => None,
        },
    }
}

#[derive(Debug, sqlx::FromRow)]
struct ProviderRow {
    id: Uuid,
    kind: String,
    name: String,
    model: String,
    embed_model: Option<String>,
    base_url: Option<String>,
    api_key: Option<Vec<u8>>,
    legacy_key: Option<String>,
}

const PROVIDER_COLS: &str = "id, kind, name, model, embed_model, base_url, api_key, legacy_key";

impl ProviderRow {
    fn kind(&self) -> ProviderKind {
        ProviderKind::parse(&self.kind).unwrap_or(ProviderKind::Off)
    }

    fn conn(&self, key: Option<&ServerKey>) -> Conn {
        let api_key = match (&self.api_key, key) {
            (Some(sealed), Some(k)) => k.open(sealed).ok().and_then(|b| String::from_utf8(b).ok()),
            _ => self.legacy_key.clone(),
        };
        Conn {
            kind: self.kind(),
            model: self.model.clone(),
            embed_model: self.embed_model.clone(),
            url: self.base_url.clone(),
            api_key,
        }
    }

    fn info(&self) -> AiProviderInfo {
        AiProviderInfo {
            id: self.id,
            kind: self.kind(),
            name: self.name.clone(),
            model: self.model.clone(),
            embed_model: self.embed_model.clone(),
            base_url: self.base_url.clone(),
            has_api_key: self.api_key.is_some() || self.legacy_key.is_some(),
        }
    }
}

async fn provider_row(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<ProviderRow> {
    sqlx::query_as::<_, ProviderRow>(&format!(
        "SELECT {PROVIDER_COLS} FROM ai_providers WHERE id = $1 AND household_id = $2"
    ))
    .bind(id)
    .bind(household_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("AI provider"))
}

#[derive(Debug, sqlx::FromRow)]
struct CapRow {
    capability: String,
    source: String,
    provider_id: Option<Uuid>,
    provider_model: Option<String>,
    model_id: Option<String>,
}

const CAP_COLS: &str = "capability, source, provider_id, provider_model, model_id";

async fn cap_rows(db: &PgPool, household_id: Uuid) -> Result<Vec<CapRow>> {
    Ok(sqlx::query_as::<_, CapRow>(&format!(
        "SELECT {CAP_COLS} FROM ai_capabilities WHERE household_id = $1"
    ))
    .bind(household_id)
    .fetch_all(db)
    .await?)
}

/// What a household has set for a capability, or its default.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Setting {
    source: Source,
    provider_id: Option<Uuid>,
    provider_model: Option<String>,
    model_id: Option<String>,
}

/// Whether the operator's provider can do `cap` now.
fn server_serves(cap: Capability, server: &Conn) -> bool {
    match cap {
        Capability::Embeddings => server.embed_model_name().is_some(),
        Capability::Voice => server.transcriber().is_some(),
        _ => server.ready(),
    }
}

impl Setting {
    /// The household's choice, else the operator's provider (see [`Capability::uses_server`]),
    /// else the local model made for it, else [`Capability::fallback`].
    /// `removed`: models the admin deleted, which are nobody's default any more.
    fn of(
        cap: Capability,
        row: Option<&CapRow>,
        server: &Conn,
        models: &Models,
        removed: &[String],
    ) -> Self {
        if let Some(chosen) = Self::chosen(cap, row, server) {
            return chosen;
        }
        if cap.uses_server() && server_serves(cap, server) {
            return Self::plain(Source::Default);
        }
        match default_model(cap, models, removed) {
            Some(m) => Self {
                model_id: Some(m.id.clone()),
                ..Self::plain(Source::Local)
            },
            None => Self::plain(cap.fallback()),
        }
    }

    /// The household's choice. The operator's provider, once it is gone, is no choice any more.
    fn chosen(cap: Capability, row: Option<&CapRow>, server: &Conn) -> Option<Self> {
        row.map(|r| Self {
            source: Source::parse(&r.source),
            provider_id: r.provider_id,
            provider_model: r.provider_model.clone(),
            model_id: r.model_id.clone(),
        })
        .filter(|s| s.source != Source::Default || server_serves(cap, server))
    }

    fn plain(source: Source) -> Self {
        Self {
            source,
            provider_id: None,
            provider_model: None,
            model_id: None,
        }
    }
}

/// The local model that does `cap` until the household chooses, downloaded or not.
fn default_model<'a>(
    cap: Capability,
    models: &'a Models,
    removed: &[String],
) -> Option<&'a homy_models::ModelSpec> {
    cap.local()
        .filter(|_| !cap.simple_first())
        .and_then(|c| models.catalog.default_for(c))
        .filter(|m| !removed.contains(&m.id))
}

/// The default local model for `cap` when it is on this server, whatever the household chose.
pub async fn default_ready(
    db: &PgPool,
    models: &Models,
    cap: Capability,
) -> Result<Option<String>> {
    let removed = crate::models::removed(db).await?;
    Ok(default_model(cap, models, &removed)
        .filter(|m| models.store.installed(m))
        .map(|m| m.id.clone()))
}

/// What a capability resolves to.
enum Resolved {
    Off,
    Simple,
    Provider(Conn),
    Local(String),
}

async fn resolve(
    db: &PgPool,
    household_id: Uuid,
    d: &AiDefaults,
    models: Option<&Models>,
    cap: Capability,
) -> Result<Resolved> {
    let row = sqlx::query_as::<_, CapRow>(&format!(
        "SELECT {CAP_COLS} FROM ai_capabilities WHERE household_id = $1 AND capability = $2"
    ))
    .bind(household_id)
    .bind(cap.as_str())
    .fetch_optional(db)
    .await?;
    let server = server_conn(d);
    let chosen = Setting::chosen(cap, row.as_ref(), &server);
    let is_chosen = chosen.is_some();
    let setting = match (chosen, models) {
        (Some(s), _) => s,
        (None, Some(m)) => Setting::of(cap, None, &server, m, &crate::models::removed(db).await?),
        (None, None) if cap.uses_server() && server_serves(cap, &server) => {
            Setting::plain(Source::Default)
        }
        (None, None) => Setting::plain(cap.fallback()),
    };
    // Until its model is here, a capability does without: the simple way, or not at all.
    let source = match (&setting.source, &setting.model_id) {
        (Source::Local, Some(id)) if models.is_none_or(|m| m.ready(id).is_none()) => {
            if !is_chosen {
                cap.fallback()
            } else if cap.sources().contains(&Source::Simple) {
                Source::Simple
            } else {
                Source::Off
            }
        }
        (s, _) => *s,
    };
    Ok(match source {
        Source::Off => Resolved::Off,
        Source::Simple => Resolved::Simple,
        Source::Default if cap == Capability::Voice => Resolved::Provider(server.listening(None)),
        Source::Default => Resolved::Provider(server),
        Source::Provider => {
            let Some(id) = setting.provider_id else {
                return Ok(Resolved::Off);
            };
            let mut conn = provider_row(db, household_id, id)
                .await?
                .conn(d.key.as_ref());
            if cap == Capability::Voice {
                conn = conn.listening(setting.provider_model);
            } else if let Some(model) = setting.provider_model {
                match cap {
                    Capability::Embeddings => conn.embed_model = Some(model),
                    _ => conn.model = model,
                }
            }
            Resolved::Provider(conn)
        }
        Source::Local => match setting.model_id {
            Some(id) => Resolved::Local(id),
            None => Resolved::Off,
        },
    })
}

/// A provider whose calls are kept in the logs: how they went, never what was said.
struct Logged(Arc<dyn AiProvider>);

#[async_trait::async_trait]
impl AiProvider for Logged {
    fn name(&self) -> &'static str {
        self.0.name()
    }
    fn model(&self) -> &str {
        self.0.model()
    }
    async fn complete(
        &self,
        system: &str,
        prompt: &str,
    ) -> homy_ai::Result<(String, homy_ai::Usage)> {
        let service = format!("ai.{}", self.name());
        homy_logs::outbound(&service, "complete", self.0.complete(system, prompt)).await
    }
    async fn extract(&self, req: &homy_ai::ExtractRequest) -> homy_ai::Result<homy_ai::Extracted> {
        let service = format!("ai.{}", self.name());
        homy_logs::outbound(&service, "extract", self.0.extract(req)).await
    }
    async fn chat(&self, req: &homy_ai::ChatRequest<'_>) -> homy_ai::Result<homy_ai::ChatReply> {
        let service = format!("ai.{}", self.name());
        homy_logs::outbound(&service, "chat", self.0.chat(req)).await
    }
}

/// What a capability uses, ready to run.
#[derive(Clone)]
pub enum Choice {
    Off,
    /// Without AI.
    Simple,
    /// A service, or a language model on this server.
    Provider(Arc<dyn AiProvider>),
    /// The catalog id of a downloaded model that does only this.
    Local(String),
}

/// What `cap` uses for the household now. A provider that isn't ready counts as off; while a local
/// model isn't downloaded, the simple way stands in where there is one.
pub async fn choice(
    db: &PgPool,
    household_id: Uuid,
    d: &AiDefaults,
    models: &Models,
    cap: Capability,
) -> Result<Choice> {
    Ok(
        match resolve(db, household_id, d, Some(models), cap).await? {
            Resolved::Off => Choice::Off,
            Resolved::Simple => Choice::Simple,
            Resolved::Provider(c) => match c.chat() {
                Ok(p) => Choice::Provider(p),
                Err(_) => Choice::Off,
            },
            Resolved::Local(id) => match language_model(models, &id, cap) {
                Some(p) => Choice::Provider(p),
                None => Choice::Local(id),
            },
        },
    )
}

/// The language model `id` of this server, as a provider for `cap`.
fn language_model(models: &Models, id: &str, cap: Capability) -> Option<Arc<dyn AiProvider>> {
    use homy_models::llm::Priority;
    let priority = match cap {
        Capability::Chat => Priority::Person,
        Capability::PhotoCaptions => Priority::Background,
        _ => Priority::Work,
    };
    models
        .ready(id)
        .filter(|m| m.can(homy_models::Capability::Language))
        .map(|m| Arc::new(LocalProvider::new(models.llm.clone(), m.clone(), priority)) as _)
}

/// The local model the household set `cap` to, or its default one, whether or not it is ready.
pub async fn local_model(
    db: &PgPool,
    household_id: Uuid,
    models: &Models,
    cap: Capability,
) -> Result<Option<String>> {
    let rows = cap_rows(db, household_id).await?;
    if let Some(r) = rows.iter().find(|r| r.capability == cap.as_str()) {
        return Ok(r.model_id.clone());
    }
    let removed = crate::models::removed(db).await?;
    Ok(default_model(cap, models, &removed).map(|m| m.id.clone()))
}

/// The provider that does `cap` for the household (a service or a language model on this server),
/// `None` when none does or it is incomplete.
pub async fn provider_if_ready(
    db: &PgPool,
    household_id: Uuid,
    d: &AiDefaults,
    models: Option<&Models>,
    cap: Capability,
) -> Result<Option<Arc<dyn AiProvider>>> {
    match resolve(db, household_id, d, models, cap).await? {
        Resolved::Provider(c) if c.ready() => c.chat().map(Some),
        Resolved::Local(id) => Ok(models.and_then(|m| language_model(m, &id, cap))),
        _ => Ok(None),
    }
}

/// What turns texts into vectors for document search: a provider, or a model on this server.
pub enum TextEmbedder<'a> {
    Provider(Arc<dyn Embedder>),
    Local {
        models: &'a Models,
        spec: &'a homy_models::ModelSpec,
        /// What its vectors are stored under, never the name of a provider's model.
        name: String,
    },
}

impl TextEmbedder<'_> {
    /// What the vectors are stored under: only vectors of the same name can be compared.
    pub fn model(&self) -> &str {
        match self {
            Self::Provider(e) => e.model(),
            Self::Local { name, .. } => name,
        }
    }

    /// The least similarity (cosine) between a search and what it finds, when it is known.
    pub fn least_similarity(&self) -> Option<f64> {
        match self {
            Self::Provider(_) => None,
            Self::Local { spec, .. } => spec.search_min,
        }
    }

    /// The vector of a search.
    pub async fn query(&self, text: &str) -> std::result::Result<Option<Vec<f32>>, String> {
        let mut v = self
            .embed(&[text.to_string()], homy_models::embed::TextRole::Query)
            .await?;
        Ok(v.pop())
    }

    /// The vectors of texts to find.
    pub async fn passages(&self, texts: &[String]) -> std::result::Result<Vec<Vec<f32>>, String> {
        self.embed(texts, homy_models::embed::TextRole::Passage)
            .await
    }

    async fn embed(
        &self,
        texts: &[String],
        role: homy_models::embed::TextRole,
    ) -> std::result::Result<Vec<Vec<f32>>, String> {
        match self {
            Self::Provider(e) => homy_logs::outbound("ai", "embed", e.embed(texts))
                .await
                .map_err(|e| e.to_string()),
            Self::Local { models, spec, .. } => models
                .runtime
                .embed_texts(spec, texts, role)
                .await
                .map_err(|e| e.to_string()),
        }
    }
}

/// The household's embedder for document search; `None` keeps search text-only.
pub async fn embedder<'a>(
    db: &PgPool,
    household_id: Uuid,
    d: &AiDefaults,
    models: &'a Models,
) -> Result<Option<TextEmbedder<'a>>> {
    Ok(
        match resolve(db, household_id, d, Some(models), Capability::Embeddings).await? {
            Resolved::Provider(c) => c.embedder().map(TextEmbedder::Provider),
            Resolved::Local(id) => models.ready(&id).map(|spec| TextEmbedder::Local {
                models,
                spec,
                name: spec.vectors(),
            }),
            Resolved::Off | Resolved::Simple => None,
        },
    )
}

/// What writes down a member's words.
pub enum Listener {
    /// A model on this server (its catalog id).
    Local(String),
    Online(OpenAiTranscriber),
}

/// Who listens for the household; `None` when members write.
pub async fn listener(
    db: &PgPool,
    household_id: Uuid,
    d: &AiDefaults,
    models: &Models,
) -> Result<Option<Listener>> {
    Ok(
        match resolve(db, household_id, d, Some(models), Capability::Voice).await? {
            Resolved::Local(id) => Some(Listener::Local(id)),
            Resolved::Provider(c) => c.transcriber().map(Listener::Online),
            Resolved::Off | Resolved::Simple => None,
        },
    )
}

// ---------------------------------------------------------------- settings

/// A provider the household registered. Its API key is never returned.
#[derive(Debug, Serialize, ToSchema)]
pub struct AiProviderInfo {
    pub id: Uuid,
    pub kind: ProviderKind,
    pub name: String,
    pub model: String,
    pub embed_model: Option<String>,
    pub base_url: Option<String>,
    pub has_api_key: bool,
}

/// Register or replace a provider. `api_key`: absent keeps the stored key, `""` clears it.
#[derive(Debug, Deserialize, ToSchema)]
pub struct AiProviderInput {
    pub kind: ProviderKind,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub embed_model: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
}

/// The provider the server's operator set up.
#[derive(Debug, Serialize, ToSchema)]
pub struct ServerDefault {
    pub provider: ProviderKind,
    pub model: String,
    pub ready: bool,
    /// It can also embed documents for search.
    pub embeddings: bool,
    /// The model it embeds documents with, when it can.
    pub embed_model: Option<String>,
}

/// The online service Homy recommends for a capability.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Recommended {
    pub kind: ProviderKind,
    /// The model to use there; the provider's own when absent.
    pub model: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CapabilityState {
    pub capability: Capability,
    pub source: Source,
    pub provider_id: Option<Uuid>,
    /// The provider's model to use for this, when not its own.
    pub provider_model: Option<String>,
    pub model_id: Option<String>,
    /// The sources it can use.
    pub sources: Vec<Source>,
    /// The choice works now (provider set up, model downloaded).
    pub ready: bool,
    /// The operator's provider can do it.
    pub server_ready: bool,
    /// The local model made for it, unless the admin deleted it.
    pub default_model: Option<String>,
    pub recommended: Option<Recommended>,
}

/// A model a household can choose: on this server, or in the catalog to download.
#[derive(Debug, Serialize, ToSchema)]
pub struct LocalChoice {
    pub id: String,
    pub name: String,
    pub capabilities: Vec<homy_models::Capability>,
    /// What it is the default for.
    pub default_for: Vec<homy_models::Capability>,
    pub commercial_use: bool,
    /// Download size.
    pub size: u64,
    pub status: ModelStatus,
    /// Bytes downloaded so far, while downloading.
    pub bytes_done: u64,
    /// Language models: what it needs and how well it suits this server.
    pub language: Option<crate::models::LanguageModel>,
    /// How it did in Homy's tests, when it was tested.
    pub tests: Option<homy_models::ModelTests>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AiSettings {
    pub providers: Vec<AiProviderInfo>,
    pub capabilities: Vec<CapabilityState>,
    pub server_default: ServerDefault,
    pub local_models: Vec<LocalChoice>,
    /// What this server has to run language models with.
    pub hardware: homy_models::Hardware,
}

/// Choose what a capability uses.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CapabilityInput {
    pub source: Source,
    #[serde(default)]
    pub provider_id: Option<Uuid>,
    /// A model of the provider to use for this instead of its own.
    #[serde(default)]
    pub provider_model: Option<String>,
    #[serde(default)]
    pub model_id: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AiTestResult {
    pub ok: bool,
    /// What answered, e.g. "Claude · claude-opus-5-5".
    pub target: String,
    pub latency_ms: u64,
    pub error: Option<String>,
}

fn blank_to_none(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

async fn providers(db: &PgPool, household_id: Uuid) -> Result<Vec<ProviderRow>> {
    Ok(sqlx::query_as::<_, ProviderRow>(&format!(
        "SELECT {PROVIDER_COLS} FROM ai_providers WHERE household_id = $1 ORDER BY created_at, id"
    ))
    .bind(household_id)
    .fetch_all(db)
    .await?)
}

pub async fn get(
    db: &PgPool,
    household_id: Uuid,
    d: &AiDefaults,
    models: &Models,
) -> Result<AiSettings> {
    let rows = providers(db, household_id).await?;
    let caps = cap_rows(db, household_id).await?;
    let server = server_conn(d);
    let removed = crate::models::removed(db).await?;
    let capabilities = Capability::ALL
        .into_iter()
        .map(|cap| {
            let row = caps.iter().find(|r| r.capability == cap.as_str());
            let Setting {
                source,
                provider_id,
                provider_model,
                model_id,
            } = Setting::of(cap, row, &server, models, &removed);
            let ready = match source {
                Source::Off => false,
                Source::Simple => true,
                Source::Default => server_serves(cap, &server),
                Source::Provider => rows
                    .iter()
                    .find(|p| Some(p.id) == provider_id)
                    .is_some_and(|p| p.conn(d.key.as_ref()).ready()),
                Source::Local => model_id
                    .as_deref()
                    .is_some_and(|m| models.ready(m).is_some()),
            };
            CapabilityState {
                capability: cap,
                source,
                provider_id,
                provider_model,
                model_id,
                sources: cap.sources().to_vec(),
                ready,
                server_ready: cap.sources().contains(&Source::Default)
                    && server_serves(cap, &server),
                default_model: default_model(cap, models, &removed).map(|m| m.id.clone()),
                recommended: cap.recommended(),
            }
        })
        .collect();
    Ok(AiSettings {
        providers: rows.iter().map(ProviderRow::info).collect(),
        capabilities,
        server_default: ServerDefault {
            provider: server.kind,
            model: server.model.clone(),
            ready: server.ready(),
            embeddings: server.embedder().is_some(),
            embed_model: server.embed_model_name(),
        },
        local_models: crate::models::list(db, models)
            .await?
            .models
            .into_iter()
            .map(|m| LocalChoice {
                id: m.id,
                name: m.name,
                capabilities: m.capabilities,
                default_for: m.default_for,
                commercial_use: m.commercial_use,
                size: m.size,
                status: m.status,
                bytes_done: m.bytes_done,
                language: m.language,
                tests: m.tests,
            })
            .collect(),
        hardware: models.hardware.clone(),
    })
}

fn check_url(url: &Option<String>) -> Result<()> {
    if let Some(u) = url
        && !(u.starts_with("http://") || u.starts_with("https://"))
    {
        return Err(Error::validation(
            "the URL must start with http:// or https://",
        ));
    }
    Ok(())
}

/// Register a provider (admin).
pub async fn add_provider(
    db: &PgPool,
    household_id: Uuid,
    input: AiProviderInput,
    d: &AiDefaults,
) -> Result<AiProviderInfo> {
    save_provider(db, household_id, None, input, d).await
}

/// Replace a provider's settings (admin).
pub async fn update_provider(
    db: &PgPool,
    household_id: Uuid,
    id: Uuid,
    input: AiProviderInput,
    d: &AiDefaults,
) -> Result<AiProviderInfo> {
    save_provider(db, household_id, Some(id), input, d).await
}

async fn save_provider(
    db: &PgPool,
    household_id: Uuid,
    id: Option<Uuid>,
    input: AiProviderInput,
    d: &AiDefaults,
) -> Result<AiProviderInfo> {
    let kind = input.kind;
    if kind == ProviderKind::Off {
        return Err(Error::validation("choose a provider"));
    }
    let existing = match id {
        Some(id) => Some(provider_row(db, household_id, id).await?),
        None => None,
    };
    let base_url = match kind {
        ProviderKind::Claude => None,
        _ => blank_to_none(input.base_url).map(|u| u.trim_end_matches('/').to_string()),
    };
    check_url(&base_url)?;
    if kind == ProviderKind::Compatible && base_url.is_none() {
        return Err(Error::validation(
            "an OpenAI-compatible provider needs its URL",
        ));
    }
    let Some(model) = blank_to_none(input.model).or_else(|| kind.default_model().map(Into::into))
    else {
        return Err(Error::validation("choose a model"));
    };
    let name = blank_to_none(input.name).unwrap_or_else(|| kind.label().into());
    let embed_model = match kind {
        ProviderKind::Claude => None,
        _ => blank_to_none(input.embed_model),
    };
    // None keeps the stored key; "" clears it.
    let (api_key, legacy_key) = match input.api_key.as_deref().map(str::trim) {
        None => match &existing {
            Some(e) => (e.api_key.clone(), e.legacy_key.clone()),
            None => (None, None),
        },
        Some("") => (None, None),
        Some(k) => {
            let key = d
                .key
                .as_ref()
                .ok_or_else(|| Error::Unavailable("the server key is missing".into()))?;
            (Some(key.seal(k.as_bytes())), None)
        }
    };
    if kind.needs_key() && api_key.is_none() && legacy_key.is_none() {
        return Err(Error::validation("this provider needs an API key"));
    }
    let row = sqlx::query_as::<_, ProviderRow>(&format!(
        "INSERT INTO ai_providers
            (id, household_id, kind, name, model, embed_model, base_url, api_key, legacy_key)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (id) DO UPDATE SET kind = EXCLUDED.kind, name = EXCLUDED.name,
            model = EXCLUDED.model, embed_model = EXCLUDED.embed_model,
            base_url = EXCLUDED.base_url, api_key = EXCLUDED.api_key,
            legacy_key = EXCLUDED.legacy_key
         RETURNING {PROVIDER_COLS}"
    ))
    .bind(id.unwrap_or_else(Uuid::now_v7))
    .bind(household_id)
    .bind(kind.as_str())
    .bind(name)
    .bind(model)
    .bind(embed_model)
    .bind(base_url)
    .bind(api_key)
    .bind(legacy_key)
    .fetch_one(db)
    .await?;
    // Another service has other models.
    if existing.is_some_and(|e| e.kind() != kind) {
        sqlx::query("UPDATE ai_capabilities SET provider_model = NULL WHERE provider_id = $1")
            .bind(row.id)
            .execute(db)
            .await?;
    }
    // A capability that this provider can no longer serve stops using it.
    for cap in Capability::ALL {
        if !cap.provider_ok(row.kind(), row.embed_model.as_deref()) {
            sqlx::query(
                "DELETE FROM ai_capabilities
                 WHERE household_id = $1 AND capability = $2 AND provider_id = $3",
            )
            .bind(household_id)
            .bind(cap.as_str())
            .bind(row.id)
            .execute(db)
            .await?;
        }
    }
    Ok(row.info())
}

/// Remove a provider (admin). Capabilities that used it go back to their default.
pub async fn delete_provider(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<()> {
    let r = sqlx::query("DELETE FROM ai_providers WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(household_id)
        .execute(db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("AI provider"));
    }
    Ok(())
}

/// Choose what a capability uses (admin). `can_download`: they may put new models on this server,
/// so they can choose one that isn't there yet; the caller then starts its download.
pub async fn set_capability(
    db: &PgPool,
    household_id: Uuid,
    cap: Capability,
    input: CapabilityInput,
    can_download: bool,
    d: &AiDefaults,
    models: &Models,
) -> Result<AiSettings> {
    if !cap.sources().contains(&input.source) {
        return Err(Error::validation(match cap {
            Capability::Faces | Capability::PhotoQuality => {
                "photos are only looked at for this on this server"
            }
            _ => "this source can't be used here",
        }));
    }
    if input.source == Source::Default && !server_serves(cap, &server_conn(d)) {
        return Err(Error::validation("this server has no AI service for that"));
    }
    let provider_model = match input.source {
        Source::Provider => blank_to_none(input.provider_model),
        _ => None,
    };
    let (provider_id, model_id) = match input.source {
        Source::Provider => {
            let id = input
                .provider_id
                .ok_or_else(|| Error::validation("choose a provider"))?;
            let p = provider_row(db, household_id, id).await?;
            if !cap.provider_ok(p.kind(), p.embed_model.as_deref()) {
                return Err(Error::validation(match cap {
                    Capability::Embeddings => "this provider has no embedding model",
                    _ => "this provider can't do that",
                }));
            }
            (Some(id), None)
        }
        Source::Local => {
            let id = input
                .model_id
                .ok_or_else(|| Error::validation("choose a model"))?;
            let spec = models
                .catalog
                .get(&id)
                .filter(|m| can_download || models.store.installed(m))
                .ok_or_else(|| Error::validation("that model is not downloaded on this server"))?;
            if !cap.local().is_some_and(|c| spec.can(c)) {
                return Err(Error::validation("that model can't do that"));
            }
            if !models.store.installed(spec) {
                crate::models::check_download(models, spec).await?;
            }
            (None, Some(id))
        }
        Source::Default | Source::Simple | Source::Off => (None, None),
    };
    sqlx::query(
        "INSERT INTO ai_capabilities
            (household_id, capability, source, provider_id, model_id, provider_model)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (household_id, capability) DO UPDATE SET source = EXCLUDED.source,
            provider_id = EXCLUDED.provider_id, model_id = EXCLUDED.model_id,
            provider_model = EXCLUDED.provider_model",
    )
    .bind(household_id)
    .bind(cap.as_str())
    .bind(input.source.as_str())
    .bind(provider_id)
    .bind(model_id)
    .bind(provider_model)
    .execute(db)
    .await?;
    get(db, household_id, d, models).await
}

fn label(c: &Conn) -> String {
    format!("{} · {}", c.kind.label(), c.model)
}

async fn ping_chat(c: &Conn) -> AiTestResult {
    let mut result = AiTestResult {
        ok: false,
        target: label(c),
        latency_ms: 0,
        error: None,
    };
    let p = match c.chat() {
        Ok(p) => p,
        Err(e) => {
            result.error = Some(e.to_string());
            return result;
        }
    };
    let start = Instant::now();
    match p
        .complete(
            "You are a connectivity check. Reply with the single word OK.",
            "ping",
        )
        .await
    {
        Ok(_) => result.ok = true,
        Err(e) => result.error = Some(e.to_string()),
    }
    result.latency_ms = start.elapsed().as_millis() as u64;
    result
}

async fn ping_embed(c: &Conn) -> AiTestResult {
    let mut result = AiTestResult {
        ok: false,
        target: format!(
            "{} · {}",
            c.kind.label(),
            c.embed_model
                .as_deref()
                .or(c.kind.default_embed_model())
                .unwrap_or("-")
        ),
        latency_ms: 0,
        error: None,
    };
    let Some(e) = c.embedder() else {
        result.error = Some("this provider has no embedding model".into());
        return result;
    };
    let start = Instant::now();
    match e.embed(&["ping".into()]).await {
        Ok(v) if v.first().is_some_and(|v| !v.is_empty()) => result.ok = true,
        Ok(_) => result.error = Some("the provider returned no embedding".into()),
        Err(e) => result.error = Some(e.to_string()),
    }
    result.latency_ms = start.elapsed().as_millis() as u64;
    result
}

/// Have it listen to a second of a low note.
async fn ping_voice(c: &Conn) -> AiTestResult {
    let mut result = AiTestResult {
        ok: false,
        target: label(c),
        latency_ms: 0,
        error: None,
    };
    let Some(t) = c.transcriber() else {
        result.error = Some("this provider can't listen".into());
        return result;
    };
    let note: Vec<f32> = (0..homy_models::audio::RATE)
        .map(|i| (i as f32 * 0.08).sin() * 0.1)
        .collect();
    let start = Instant::now();
    match t.transcribe(homy_models::audio::wav(&note)).await {
        Ok(_) => result.ok = true,
        Err(e) => result.error = Some(e.to_string()),
    }
    result.latency_ms = start.elapsed().as_millis() as u64;
    result
}

/// Send a tiny request to one of the household's providers (admin).
pub async fn test_provider(
    db: &PgPool,
    household_id: Uuid,
    id: Uuid,
    d: &AiDefaults,
) -> Result<AiTestResult> {
    let row = provider_row(db, household_id, id).await?;
    Ok(ping_chat(&row.conn(d.key.as_ref())).await)
}

/// Try what a capability uses now (admin).
pub async fn test_capability(
    db: &PgPool,
    household_id: Uuid,
    cap: Capability,
    d: &AiDefaults,
    models: &Models,
) -> Result<AiTestResult> {
    Ok(
        match resolve(db, household_id, d, Some(models), cap).await? {
            Resolved::Off => AiTestResult {
                ok: false,
                target: "Off".into(),
                latency_ms: 0,
                error: Some("this is turned off".into()),
            },
            Resolved::Simple => AiTestResult {
                ok: true,
                target: "Simple".into(),
                latency_ms: 0,
                error: None,
            },
            Resolved::Provider(c) if cap == Capability::Embeddings => ping_embed(&c).await,
            Resolved::Provider(c) if cap == Capability::Voice => ping_voice(&c).await,
            Resolved::Provider(c) => ping_chat(&c).await,
            Resolved::Local(id) => crate::models::test(db, models, &id).await,
        },
    )
}

/// Seal API keys stored before keys were sealed (once, at start).
pub async fn seal_legacy_keys(db: &PgPool, key: &ServerKey) -> Result<()> {
    let rows: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, legacy_key FROM ai_providers WHERE legacy_key IS NOT NULL")
            .fetch_all(db)
            .await?;
    for (id, plain) in rows {
        sqlx::query("UPDATE ai_providers SET api_key = $2, legacy_key = NULL WHERE id = $1")
            .bind(id)
            .bind(key.seal(plain.as_bytes()))
            .execute(db)
            .await?;
    }
    Ok(())
}

/// Map provider errors onto API errors.
pub fn ai_error(e: AiError) -> Error {
    match e {
        AiError::NotConfigured => not_configured(),
        AiError::Unsupported(m) => Error::Validation(m),
        AiError::Refused(_) | AiError::Truncated | AiError::InvalidOutput(_) => {
            Error::Unavailable(e.to_string())
        }
        AiError::Provider(m) => Error::Unavailable(format!("AI provider error: {m}")),
    }
}

// ---------------------------------------------------------------- usage and limits

/// What an AI call was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageKind {
    /// One member message to the assistant (whatever the number of model turns).
    Chat,
    /// A document or inbox item read with AI.
    Scan,
    /// Bank transactions categorized for the household.
    Categorize,
    /// Photos described or tagged by a provider for the household.
    Photos,
}

impl UsageKind {
    fn as_str(self) -> &'static str {
        match self {
            UsageKind::Chat => "chat",
            UsageKind::Scan => "scan",
            UsageKind::Categorize => "categorize",
            UsageKind::Photos => "photos",
        }
    }
}

/// Add calls and tokens to a member's usage this month. `None` is household-level work.
pub async fn record(
    db: &PgPool,
    household_id: Uuid,
    user_id: Option<Uuid>,
    kind: UsageKind,
    calls: i32,
    usage: homy_ai::Usage,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO ai_usage (household_id, user_id, month, kind, calls, input_tokens, output_tokens)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (household_id, user_id, month, kind) DO UPDATE SET
             calls = ai_usage.calls + EXCLUDED.calls,
             input_tokens = ai_usage.input_tokens + EXCLUDED.input_tokens,
             output_tokens = ai_usage.output_tokens + EXCLUDED.output_tokens",
    )
    .bind(household_id)
    .bind(user_id.unwrap_or(Uuid::nil()))
    .bind(crate::members::this_month())
    .bind(kind.as_str())
    .bind(calls)
    .bind(usage.input_tokens)
    .bind(usage.output_tokens)
    .execute(db)
    .await?;
    Ok(())
}

/// Why AI cannot run for a member right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    /// The owner turned AI off for them.
    Off,
    /// This month's limit of assistant messages is reached.
    Messages(i32),
    /// This month's limit of documents read with AI is reached.
    Scans(i32),
}

impl Blocked {
    /// An English explanation that names the limit and who can change it.
    pub fn message(self) -> String {
        match self {
            Blocked::Off => {
                "The assistant is turned off for you. The household owner can turn it on in \
                 Settings → Members."
                    .into()
            }
            Blocked::Messages(n) => format!(
                "You've reached this month's limit of {n} assistant messages. The household owner \
                 can raise it in Settings → Members."
            ),
            Blocked::Scans(n) => format!(
                "This month's limit of {n} documents read with AI is reached, so this one waits \
                 in the inbox for you to file it. The household owner can raise the limit."
            ),
        }
    }
}

/// Whether the member's policy lets them use AI for `kind` now. Household work is never blocked.
pub async fn blocked(
    db: &PgPool,
    household_id: Uuid,
    user_id: Option<Uuid>,
    kind: UsageKind,
) -> Result<Option<Blocked>> {
    let Some(user_id) = user_id else {
        return Ok(None);
    };
    let p = crate::members::policy_of(db, household_id, user_id).await?;
    if !p.ai_enabled {
        return Ok(Some(Blocked::Off));
    }
    let limit = match kind {
        UsageKind::Chat => p.ai_monthly_messages.map(Blocked::Messages),
        UsageKind::Scan => p.ai_monthly_scans.map(Blocked::Scans),
        UsageKind::Categorize | UsageKind::Photos => None,
    };
    let Some(limit) = limit else {
        return Ok(None);
    };
    let used: i32 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(calls), 0)::INT FROM ai_usage
         WHERE household_id = $1 AND user_id = $2 AND month = $3 AND kind = $4",
    )
    .bind(household_id)
    .bind(user_id)
    .bind(crate::members::this_month())
    .bind(kind.as_str())
    .fetch_one(db)
    .await?;
    let max = match limit {
        Blocked::Messages(n) | Blocked::Scans(n) => n,
        Blocked::Off => 0,
    };
    Ok((used >= max).then_some(limit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_default_follows_the_environment() {
        let d = AiDefaults {
            anthropic_api_key: Some("sk".into()),
            model: Some("claude-sonnet-5-5".into()),
            ..AiDefaults::default()
        };
        let c = server_conn(&d);
        assert_eq!(c.kind, ProviderKind::Claude);
        assert_eq!(c.model, "claude-sonnet-5-5");
        assert!(c.ready());
        assert!(c.embedder().is_none(), "Claude has no embeddings");
        assert_eq!(c.embed_model_name(), None);

        let c = server_conn(&AiDefaults::default());
        assert_eq!(c.model, DEFAULT_CLAUDE_MODEL);
        assert!(!c.ready());

        let c = server_conn(&AiDefaults {
            provider: ProviderKind::Ollama,
            ..AiDefaults::default()
        });
        assert_eq!(c.model, DEFAULT_OLLAMA_MODEL);
        assert!(c.ready() && c.embedder().is_some());
        assert!(c.embed_model_name().is_some());

        let c = server_conn(&AiDefaults {
            provider: ProviderKind::Openai,
            openai_api_key: Some("k".into()),
            ..AiDefaults::default()
        });
        assert_eq!(c.model, DEFAULT_OPENAI_MODEL);
        assert!(c.ready() && c.embedder().is_some());
    }

    #[test]
    fn defaults_come_in_order() {
        for c in [Capability::Faces, Capability::PhotoQuality] {
            assert!(!c.sources().contains(&Source::Provider), "{c:?} stays here");
        }
        let models = Models::new(&std::env::temp_dir().join("homy-none"), None, None).unwrap();
        let all: Vec<String> = models.catalog.models.iter().map(|m| m.id.clone()).collect();
        let none = server_conn(&AiDefaults::default());
        let claude = server_conn(&AiDefaults {
            anthropic_api_key: Some("sk".into()),
            ..AiDefaults::default()
        });
        let source = |c, server: &Conn, removed: &[String]| {
            Setting::of(c, None, server, &models, removed).source
        };
        for c in Capability::ALL {
            let expected = match c {
                Capability::Chat | Capability::Translation => Source::Off,
                _ => Source::Simple,
            };
            // Everything a small local model can do starts with one, else goes without AI. A
            // language model is large: someone chooses it.
            let local = match c.local() {
                Some(homy_models::Capability::Language) => expected,
                Some(_) if !c.simple_first() => Source::Local,
                _ => expected,
            };
            assert_eq!(source(c, &none, &[]), local, "{c:?}");
            assert_eq!(source(c, &none, &all), expected, "{c:?}");
            // The operator's provider comes first for words, never for photos and scans.
            let words = matches!(
                c,
                Capability::Chat
                    | Capability::DocumentReading
                    | Capability::Sorting
                    | Capability::Translation
            );
            let with_key = if words { Source::Default } else { local };
            assert_eq!(source(c, &claude, &[]), with_key, "{c:?}");
            // Choosing the operator's provider counts while it is there.
            let row = CapRow {
                capability: c.as_str().into(),
                source: "default".into(),
                provider_id: None,
                provider_model: None,
                model_id: None,
            };
            let gone = Setting::of(c, Some(&row), &none, &models, &[]);
            assert_eq!(gone.source, local);
            assert!(c.sources().contains(&expected));
            assert_eq!(Capability::parse(c.as_str()), Some(c));
            if let Some(r) = c.recommended() {
                assert!(c.provider_ok(r.kind, None), "{c:?}");
            }
        }
        assert!(!Capability::Embeddings.provider_ok(ProviderKind::Claude, Some("x")));
        assert!(!Capability::Embeddings.provider_ok(ProviderKind::Compatible, None));
        assert!(Capability::Embeddings.provider_ok(ProviderKind::Compatible, Some("e")));
        assert!(Capability::Embeddings.provider_ok(ProviderKind::Ollama, None));
        assert!(!Capability::Voice.provider_ok(ProviderKind::Claude, None));
        assert!(!Capability::Voice.provider_ok(ProviderKind::Ollama, None));
        assert!(!server_serves(Capability::Voice, &claude));
        let openai = server_conn(&AiDefaults {
            provider: ProviderKind::Openai,
            openai_api_key: Some("k".into()),
            ..AiDefaults::default()
        });
        // It could listen, but a voice only leaves the house when the household says so.
        assert!(server_serves(Capability::Voice, &openai));
        assert_eq!(source(Capability::Voice, &openai, &[]), Source::Local);
        assert_eq!(openai.listening(None).model, DEFAULT_OPENAI_VOICE_MODEL);
    }
}
