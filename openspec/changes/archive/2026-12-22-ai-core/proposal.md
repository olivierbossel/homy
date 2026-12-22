# Proposal

## Why

Scanning invoices, categorizing transactions and answering questions all need a language model.
They also need somewhere to run slow work outside the request path. Every later module builds
on this.

## What Changes

- New `homy-ai` crate:
  - `AiProvider` trait with `complete` (text) and `extract` (JSON-schema structured output over
    images and PDFs).
  - `Embedder` trait.
  - `ClaudeProvider`, built on the official `anthropic` Rust SDK. Default model is
    `claude-opus-5-5`. Server-side refusal fallbacks are on.
  - `OllamaProvider` and `OllamaEmbedder` for fully local installs.
- New `homy-jobs` crate: a Postgres job queue (`FOR UPDATE SKIP LOCKED`) with retries and
  backoff, recovery of stale locks, and a worker that runs registered handlers.
- AI settings for each household, stored in the database:
  - Provider: Claude, Ollama or Off.
  - Model.
  - API key. It is write-only and never returned.
  - Ollama URL.
  - Embedding model.
  - When a household sets no key, the server uses `ANTHROPIC_API_KEY`.
- Endpoints: `GET /ai/settings`, `PUT /ai/settings` (admin) and `POST /ai/test` (admin).
- App: an "AI" settings tab, with its hooks in `packages/core`.

## Capabilities

### New Capabilities
- `ai`: provider configuration and the provider contract used by the other modules.
- `jobs`: durable background work.

### Modified Capabilities
- None.

## Non-goals

- Chat with tools and the MCP server. These come in step 14, `assistant`.
- Hosted embedding APIs such as Voyage, and the vector store schema. The vector store arrives
  with documents.
- Encrypting stored keys at rest. The database is assumed to be private to the installation.

## Impact

- Adds two crates, a migration (`ai_settings`, `jobs`), API routes, a settings tab and strings.
