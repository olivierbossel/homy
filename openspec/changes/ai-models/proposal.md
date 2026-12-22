## Why

Homy Photos is about to analyse photos: faces, things and animals, documents, search by
description. The owner must decide who does that analysis. A cloud provider is convenient but sees
the photos, and face data is biometric. Today a household picks one provider (Claude or Ollama) for
everything, and Homy cannot run a model of its own.

## What Changes

- Households register **several providers**: Claude, OpenAI, Ollama, or any server that speaks
  OpenAI's API (LM Studio, vLLM, LocalAI, Mistral, OpenRouter…). API keys are now sealed with the
  server key, like storage credentials.
- Each **AI capability** is set on its own: the assistant and reading, document search, photo
  search, things and animals, photo descriptions, documents among photos, and faces. Each uses
  the server default, one of the household's providers, a model downloaded to this server, or
  nothing. Faces only take models on this server. Photo analysis is off until the owner turns it
  on.
- The installation admin downloads **open models** to the server from **Installation → Models**: a
  curated catalog (CLIP for photo search, tags and documents; InsightFace for faces), with size,
  license and progress. Files are checked against their SHA-256 and run with ONNX Runtime on the
  server.
- `homy-ai` gains an OpenAI / OpenAI-compatible provider and embedder.
- **BREAKING (API):** `PUT /ai/settings` and `POST /ai/test` are replaced by `/ai/providers`
  and `/ai/capabilities/{capability}`. Existing settings move to the new tables.

## Capabilities

### New Capabilities

### Modified Capabilities
- `ai`: provider settings become a list of providers plus a choice per capability; connectivity
  tests per provider and per capability; local models.
- `instance`: the installation admin manages downloaded models.

## Impact

- New crate `homy-models` (catalog, checked downloads, ONNX Runtime via `ort`).
- Migration `0032_ai_models.sql`: `ai_providers`, `ai_capabilities`, `ai_models`; moves and drops
  `ai_settings`.
- New settings: `OPENAI_API_KEY`, `HOMY_MODEL_CATALOG`. Models live in `HOMY_DATA_DIR/models`.
- Settings → AI is redesigned; Installation gains a Models tab.
