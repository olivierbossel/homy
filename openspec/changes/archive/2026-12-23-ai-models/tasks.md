## 1. Server

- [x] 1.1 `homy-ai`: OpenAI / OpenAI-compatible provider and embedder, with unit tests against a fake server
- [x] 1.2 `homy-models`: catalog, checked downloads (http and file), ONNX Runtime with self-test; tests with a tiny ONNX model
- [x] 1.3 Migration 0032: providers, capabilities, models; move `ai_settings`
- [x] 1.4 `ai.rs`: providers with sealed keys, capabilities with allowed sources, resolution, tests
- [x] 1.5 `models.rs`: list, download with progress, remove, test, recover on start
- [x] 1.6 Routes `/ai/providers`, `/ai/capabilities/{capability}`, `/instance/models`
- [x] 1.7 Integration tests: keys, validation, local models, migrated keys; existing tests moved to the new API

## 2. Client

- [x] 2.1 Hooks for providers, capabilities and models; EN/FR strings
- [x] 2.2 Settings → AI: what Homy uses (per capability) and providers
- [x] 2.3 Installation → Models: catalog, download progress, test, delete
- [x] 2.4 Phone backup: folder changes made quickly no longer undo each other (optimistic cache)

## 3. Tests and docs

- [x] 3.1 e2e: add a provider and use it, member read-only, admin downloads a model, a household uses it, deleting it turns it off
- [x] 3.2 Docs: providers, local models, new settings
