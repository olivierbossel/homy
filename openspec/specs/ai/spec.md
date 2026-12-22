# ai Specification

## Purpose
TBD - created by archiving change ai-core. Update Purpose after archive.

## Requirements

### Requirement: AI provider settings per household
Each household SHALL choose its AI provider: Claude, Ollama, or off. It SHALL also choose a model,
and an API key or Ollama URL. When the household leaves a setting empty, the server SHALL use its
environment default.

#### Scenario: Admin configures Claude
- **WHEN** an admin saves provider `claude`, a model and an API key
- **THEN** later AI calls for that household use Claude with that model and key

#### Scenario: API key is write-only
- **WHEN** any member reads the AI settings
- **THEN** the response says whether a key is set, but never contains the key itself

#### Scenario: Members cannot change AI settings
- **WHEN** a member without the admin role updates the AI settings
- **THEN** the request is rejected with 403

### Requirement: Provider connectivity test
Admins SHALL be able to test the configured provider with a short request. The result SHALL
report success, the provider, the model and the latency, or the error.

#### Scenario: AI disabled
- **WHEN** the provider is off and an admin runs the test
- **THEN** the response reports that AI is not configured

### Requirement: Structured extraction contract
Each provider SHALL return JSON that matches a caller-supplied JSON schema. It SHALL work from
text instructions and image attachments, and Claude SHALL also accept PDF attachments. Refusals,
truncated output and unsupported attachments SHALL be reported as typed errors, never as partial
results.

#### Scenario: Claude extraction
- **WHEN** an image and a schema are sent to the Claude provider
- **THEN** the request uses structured outputs and the configured model, with refusal fallbacks
  enabled
- **AND** the parsed JSON object is returned

#### Scenario: Refusal
- **WHEN** the model stops with a refusal
- **THEN** the provider returns a refusal error
