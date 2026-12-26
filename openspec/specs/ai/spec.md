# ai Specification

## Purpose
Defines how Homy uses AI models: the providers and models a household chooses for each capability,
the shape of what they return, and how their use is measured, limited and tested.

## Requirements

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

### Requirement: AI usage metering
Every AI call SHALL be recorded per household, member, month and kind (chat, scan, categorize),
with the call count and the input and output tokens the provider reports.

#### Scenario: A chat message is recorded
- **WHEN** a member sends a message to the assistant
- **THEN** their chat usage for the month grows by one message and the tokens used

### Requirement: AI limits
When AI is turned off for a member, or their monthly message limit is reached, the assistant SHALL
refuse with a message that names the limit and says the household owner can change it. When the
monthly scan limit is reached, uploads SHALL be kept and sent to review without AI reading, with a
note.

#### Scenario: Message limit reached
- **WHEN** a member with a limit of 1 message sends a second message in the same month
- **THEN** the server answers 409 saying the monthly assistant limit is reached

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
Each AI capability SHALL be set separately to the server default, one of the household's
providers, a model downloaded to the server, the simple way without AI, or off. The capabilities are:
- the assistant and reading (`chat`)
- document search (`embeddings`)
- text in scans (`document_text`)
- photo search
- things and animals
- photo descriptions
- documents among photos
- faces

#### Scenario: Reading scans on the server
- **WHEN** an admin sets text in scans to a downloaded PaddleOCR model
- **THEN** documents are read with it and no image is sent to a provider for its text

### Requirement: Sources a capability accepts
Each AI capability SHALL accept only the sources it can use; faces SHALL accept only local models
or off, and only photo search, photo descriptions and documents among photos SHALL accept simple.
A local model SHALL serve a capability only when it is able to; for `document_text`, that is an OCR
model.

#### Scenario: Faces stay on the server
- **WHEN** an admin sets faces to a provider
- **THEN** the request is rejected with 400

#### Scenario: Embeddings need an embedding model
- **WHEN** an admin sets document search to Claude, or to a compatible server without an embedding model
- **THEN** the request is rejected with 400

#### Scenario: No simple faces
- **WHEN** an admin sets faces to simple
- **THEN** the request is rejected with 400

### Requirement: Default AI choices
Photo search, things and animals, documents among photos, faces and text in scans SHALL default to
the server's default local model for them. When there is none, or while it is not downloaded, photo
search and documents among photos SHALL work the simple way, text in scans SHALL use the server
default, and things and animals and faces SHALL be off. Chat and embeddings SHALL default to the
server default, and photo descriptions to simple. A capability whose provider or model is removed
SHALL go back to its default. A household's own choice, off included, SHALL always win.

#### Scenario: Out of the box
- **WHEN** a household that chose nothing adds a photo of a dog once the default models are here
- **THEN** the photo is tagged on the server, without any setting

#### Scenario: Still downloading
- **WHEN** the default model for photo search is not downloaded yet
- **THEN** the settings name it as not ready, and photo search works the simple way

#### Scenario: Removing a provider
- **WHEN** an admin removes the provider the assistant uses
- **THEN** the assistant goes back to the server default

#### Scenario: Deleting a model
- **WHEN** the default model photo search uses is deleted from the server
- **THEN** photo search goes back to simple

### Requirement: AI connectivity tests
Admins SHALL be able to test a provider, and what a capability uses now, with a short request (or a
run of the local model). The result SHALL report success, what answered, the latency, or the error.

#### Scenario: Capability off
- **WHEN** an admin tests a capability that is off
- **THEN** the result is not ok and names "Off"

#### Scenario: Provider unreachable
- **WHEN** an admin tests a provider nobody answers at
- **THEN** the result is not ok and carries the provider error

### Requirement: Photo analysis in Settings
Household settings → AI SHALL show the owner and admins how far photo analysis has come (photos
analysed of the total, faces and people found). An admin SHALL be able to queue the photos not yet
analysed, and the owner SHALL be able to delete all face data after confirming. Provider calls for
photos SHALL be recorded as AI usage of kind `photos`.

#### Scenario: Member sees progress
- **WHEN** an admin who is not the owner opens Household settings → AI
- **THEN** they see the progress and counts but no button to delete face data; a plain member has
  no AI section in Household settings

### Requirement: Choices by kind
Household settings → AI SHALL group what a capability can use: without AI, local models (of this
server, or a provider on the household's network) and online services. It SHALL list every local
model of the catalog that suits the capability, with its download size when it is not on the server
and its progress while it downloads. An installation admin who picks one that is missing SHALL
start its download. A kind with nothing to choose SHALL say so, and a photo capability that lacks a
provider SHALL offer to add one.

#### Scenario: Nothing set up
- **WHEN** the owner opens the choices of photo descriptions with no provider
- **THEN** they can choose simple or off, online services says none is added, and the row offers to
  add a provider

#### Scenario: Picking a missing model
- **WHEN** an installation admin picks a model that is not on the server
- **THEN** it downloads, and the capability uses it once it is there
