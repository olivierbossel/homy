## Context

Part 5 of the phone photos plan. Part 6 (photo intelligence) needs, for each kind of analysis, to
know what to run: a provider through `homy-ai`, a local model, or nothing. The server already seals
storage credentials with `ServerKey`, runs background work, and uses pgvector.

## Decisions

### Providers and capabilities
- `ai_providers` (per household): kind, name, model, optional embedding model, optional URL, sealed
  key. A household may register several, e.g. Claude for chat and a local Ollama for embeddings.
- `ai_capabilities` (per household, per capability): `default | provider | local | off`, with the
  provider id or model id. No row means the default: the server default for chat and embeddings,
  off for photo analysis.
- Each capability declares the sources it accepts (`Capability::sources`). Faces accept only
  `local | off`, enforced in code and by a database check. Embeddings refuse Claude (no embeddings
  API) and a compatible server without an embedding model.
- Deleting a provider deletes the capability rows that used it (back to default). Saving a provider
  that can no longer serve a capability (embedding model removed) does the same.
- Resolution (`ai::provider`, `provider_if_ready`, `embedder`, `choice`) keeps the call sites of
  documents, inbox, accounts and the assistant unchanged.

### Keys
- Keys are sealed with `ServerKey` (`AiDefaults.key`). The migration cannot seal, so it copies
  existing keys to `legacy_key`; the server seals them on start (`ai::seal_legacy_keys`). Until
  then they still work.

### OpenAI and compatible servers
- One provider over Chat Completions: structured output with `response_format: json_schema`
  (strict for OpenAI), images as data URLs, PDFs as `file` parts (OpenAI only), tools as
  functions. Compatible servers get the same calls without strict mode; a key is optional.
- Embeddings through `/embeddings`, kept in input order. Document embeddings are already filtered by
  model name, so switching models does not mix vectors.

### Local models
- `homy-models` holds a catalog (JSON, built in; `HOMY_MODEL_CATALOG` replaces it for air-gapped
  servers and tests), each model with files, sizes, SHA-256, license and capabilities.
- Downloads stream into `<file>.part`, check size and SHA-256, then rename. `file://` and relative
  sources are allowed (air-gapped installs, tests). Files already complete are kept.
- Status lives in `ai_models` (downloading, failed with error, progress throttled to once a
  second). A download is a background task; a restart marks it failed so it can be started again.
  "Ready" is decided by the files being there at full size.
- `ort` (ONNX Runtime) runs models in the blocking pool, two at a time; sessions are cached and
  dropped when a model is deleted. The self-test loads every file and runs it on zeros.
- Catalog: CLIP ViT-B/32 (MIT) for photo search, tags and documents (zero-shot in part 6);
  InsightFace buffalo_s and buffalo_l for faces. Their license is non-commercial: the UI says so.
- Deleting a model turns off the capabilities that used it, in every household.

## Risks

- `ort` downloads ONNX Runtime binaries at build time (Linux x86_64/arm64, macOS): Docker builds
  need the network, as they already do for crates.
- InsightFace models are for non-commercial use. Homy is self-hosted by households; the license is
  shown before download.
