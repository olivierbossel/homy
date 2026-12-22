## REMOVED Requirements

### Requirement: AI provider settings per household
**Reason**: One provider per household is replaced by registered providers and a choice per capability.
**Migration**: Existing settings become a registered provider used for chat (and embeddings for Ollama).

### Requirement: Provider connectivity test
**Reason**: Replaced by tests per provider and per capability.
**Migration**: Use `POST /ai/providers/{id}/test` or `POST /ai/capabilities/{capability}/test`.

## ADDED Requirements

### Requirement: AI providers per household
A household SHALL register any number of AI providers: Claude, OpenAI, Ollama, or a server that
speaks OpenAI's API. Each SHALL have a name, a model, and as needed an embedding model, a URL and an
API key. Claude and OpenAI SHALL require a key; an OpenAI-compatible server SHALL require its URL.
API keys SHALL be stored sealed with the server key and never returned. Only admins SHALL add,
change, test or remove providers.

#### Scenario: Admin adds Claude
- **WHEN** an admin adds a Claude provider with a key
- **THEN** it is listed with `has_api_key` true, and the key appears nowhere in any response

#### Scenario: Key kept or cleared
- **WHEN** an admin saves the provider without a key
- **THEN** the stored key is kept; saving an empty key clears it

#### Scenario: Members read only
- **WHEN** a member adds, changes, tests or removes a provider, or changes a capability
- **THEN** the request is rejected with 403

#### Scenario: Keys from before sealing
- **WHEN** the server starts with keys stored before they were sealed
- **THEN** it seals them, and they keep working

### Requirement: AI choice per capability
Each AI capability SHALL be set separately to the server default, one of the household's providers,
a model downloaded to the server, or off: the assistant and reading (`chat`), document search
(`embeddings`), photo search, things and animals, photo descriptions, documents among photos, and
faces. Each capability SHALL accept only the sources it can use; faces SHALL accept only local
models or off. Chat and embeddings SHALL default to the server default; photo analysis SHALL be off
until an admin chooses. A capability whose provider is removed SHALL go back to its default.

#### Scenario: Faces stay on the server
- **WHEN** an admin sets faces to a provider
- **THEN** the request is rejected with 400

#### Scenario: Embeddings need an embedding model
- **WHEN** an admin sets document search to Claude, or to a compatible server without an embedding model
- **THEN** the request is rejected with 400

#### Scenario: Removing a provider
- **WHEN** an admin removes the provider the assistant uses
- **THEN** the assistant goes back to the server default

### Requirement: AI connectivity tests
Admins SHALL be able to test a provider, and what a capability uses now, with a short request (or a
run of the local model). The result SHALL report success, what answered, the latency, or the error.

#### Scenario: Capability off
- **WHEN** an admin tests a capability that is off
- **THEN** the result is not ok and names "Off"

#### Scenario: Provider unreachable
- **WHEN** an admin tests a provider nobody answers at
- **THEN** the result is not ok and carries the provider error
