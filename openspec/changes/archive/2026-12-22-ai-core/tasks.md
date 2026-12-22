## 1. Server

- [x] 1.1 `homy-ai` crate: traits, errors, `ClaudeProvider` (anthropic SDK, structured outputs, fallbacks), `OllamaProvider`, `OllamaEmbedder`
- [x] 1.2 `homy-jobs` crate: enqueue, claim (SKIP LOCKED + lease), complete/fail with backoff, worker loop with handler registry
- [x] 1.3 Migration `0003_ai_jobs.sql`: `ai_settings`, `jobs`
- [x] 1.4 `homy-core::ai`: settings get/update, env defaults, provider resolution
- [x] 1.5 Routes `GET/PUT /ai/settings`, `POST /ai/test`; worker spawned in `main`

## 2. App

- [x] 2.1 Regenerate API client; hooks `useAiSettings`, `useUpdateAiSettings`, `useTestAi` in `packages/core`
- [x] 2.2 Settings "AI" tab (provider, model, key, Ollama URL, embeddings, test) with EN/FR strings

## 3. Tests

- [x] 3.1 Claude provider against the SDK mock (request shape, refusal mapping)
- [x] 3.2 Job queue: success, retry, exhaustion, concurrent claim, stale lease
- [x] 3.3 AI settings API: key write-only, admin-only update, test when disabled
