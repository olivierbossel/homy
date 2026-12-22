# Design

## Provider contract

```rust
trait AiProvider {
    async fn complete(&self, system: &str, prompt: &str) -> Result<String>;
    async fn extract(&self, req: &ExtractRequest) -> Result<serde_json::Value>;
}
trait Embedder {
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>>;
}
```

`ExtractRequest` carries:
- a system prompt
- instructions
- a JSON schema
- attachments (bytes and MIME type)

Every module describes what it wants as a JSON schema. Each provider enforces that schema in its
own way:
- **Claude:** `output_config.format` (structured outputs).
- **Ollama:** its `format` field.

Callers then deserialize the result into their own Rust types.

## Claude

- The provider uses the official `anthropic` crate on the beta messages endpoint, which carries
  refusal fallbacks:
  - beta header `server-side-fallback-2026-07-01`
  - `fallbacks: default`
- Model: `claude-opus-5-5` unless the household chooses another one. Adaptive thinking is the
  default.
- Effort: `low` for `complete`, `medium` for `extract`.
- Attachments are sent as content blocks:
  - images: base64 image blocks (jpeg, png, gif, webp)
  - PDFs: base64 document blocks
  - anything else: `Unsupported`
- A `refusal` stop reason or a `max_tokens` stop reason becomes a typed error. It is never
  returned as partial text.

## Ollama

- Calls `POST /api/chat` with `stream: false`, `format: <schema>` and base64 images.
- PDFs are not supported. The inbox step will rasterize them or extract their text first.
- Embeddings use `POST /api/embed`. The default model is `nomic-embed-text`.

## Settings resolution

- `ai_settings` has one row per household and is created lazily.
- The provider for a request is resolved in this order:
  1. the household row
  2. environment defaults: `HOMY_AI_PROVIDER`, `HOMY_AI_MODEL`, `ANTHROPIC_API_KEY`,
     `HOMY_OLLAMA_URL`
- The resolved provider is built per call. Clients are cheap to build, and rebuilding means a
  settings change takes effect immediately.

## Jobs

The `jobs` table has these columns:
- `id`
- `household_id` (nullable)
- `kind`
- `payload` (jsonb)
- `status`: queued, running, done or failed
- `attempts` and `max_attempts`
- `run_at`
- `locked_at`
- `last_error`
- timestamps

Claiming a job:
- `UPDATE … WHERE id = (SELECT … FOR UPDATE SKIP LOCKED LIMIT 1) RETURNING *`.
- It picks jobs that are queued and due, or that are running with a lock older than the lease
  (10 minutes).

Retries and handlers:
- A failure is retried with exponential backoff (`30s * 2^attempts`, capped at 1h) until
  `max_attempts` is reached, after which the job is `failed`.
- Handlers are registered by `kind`.
- The API process runs one worker loop with a small concurrency limit. It polls every 2 seconds,
  and `pg_notify` wakes it immediately.
