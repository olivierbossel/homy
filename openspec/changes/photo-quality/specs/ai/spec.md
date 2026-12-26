## ADDED Requirements

### Requirement: What each AI capability accepts
Each AI capability SHALL accept only the sources it can use. Faces SHALL accept only simple,
local models or off; duplicates and blurry photos only simple or local models. Search, reading,
sorting, and duplicates and blurry photos SHALL NOT accept off, since their way without AI is always
there; the assistant SHALL accept off but not simple. The operator's provider SHALL be
accepted only when it is set up and can do it. A local model SHALL serve a capability only when it
is able to; for `document_text`, that is an OCR model, and
for `embeddings` a text model.

#### Scenario: Faces stay on the server
- **WHEN** an admin sets faces to a provider
- **THEN** the request is rejected with 400

#### Scenario: Embeddings need an embedding model
- **WHEN** an admin sets document search to Claude, or to a compatible server without an embedding model
- **THEN** the request is rejected with 400

#### Scenario: Faces without AI
- **WHEN** an admin sets faces to simple
- **THEN** no photo is analysed for faces, and members can still say who is in one

#### Scenario: Photos to sort out stay on the server
- **WHEN** an admin sets duplicates and blurry photos to a provider
- **THEN** the request is rejected with 400

#### Scenario: No operator's provider
- **WHEN** the server has no provider set up and an admin sets the assistant to it
- **THEN** the request is rejected with 400

## MODIFIED Requirements

### Requirement: AI choice per capability
Each AI capability SHALL be set separately to the operator's provider, one of the household's
providers (with its own model or another one of that service), a model downloaded to the server, the
simple way without AI, or off. The capabilities are:
- photos: visual analysis (`photo_vision`: search by description, things and animals, documents among
  photos), faces (`faces`), descriptions (`photo_captions`), and duplicates and blurry photos
  (`photo_quality`)
- documents: text in scans (`document_text`), reading bills, documents and bank statements
  (`document_reading`), search by meaning (`embeddings`) and sorting transactions (`sorting`)
- the assistant (`chat`)

#### Scenario: Reading scans on the server
- **WHEN** an admin sets text in scans to a downloaded PaddleOCR model
- **THEN** documents are read with it and no image is sent to a provider for its text

#### Scenario: Reading scans with a service
- **WHEN** an admin sets text in scans to a provider, and reading documents to another one
- **THEN** the first gets the image of a scan, and the second only its text
- **AND** it counts as one document read with AI

#### Scenario: Another model of the provider
- **WHEN** an admin sets sorting to a provider with another model than its own
- **THEN** transactions are sorted with that model, and the assistant keeps the provider's own

### Requirement: Default AI choices
Until the household chooses, a capability SHALL use the first of these that can do it:
1. the operator's provider when it is set up, for reading documents, document search, sorting and the
   assistant only
2. the server's default local model for it, except for duplicates and blurry photos
3. the simple way, or off for the assistant

While a local model is not downloaded, the third SHALL stand in. A capability whose provider or
model is removed SHALL go back to its default. A household's own choice, off included, SHALL always
win.

#### Scenario: Out of the box
- **WHEN** a household that chose nothing adds a photo of a dog once the default models are here
- **THEN** the photo is tagged on the server, without any setting

#### Scenario: The operator's provider
- **WHEN** the server is started with a Claude key and a household chose nothing
- **THEN** Claude reads its documents, sorts its transactions and answers in the assistant
- **AND** its photos are analysed on the server, and descriptions stay simple

#### Scenario: Documents searched on the server
- **WHEN** a household that chose nothing has a contract about a flat's rent in French, and the default models are here
- **THEN** a search for `rent` finds it, with no service and no setting

#### Scenario: Still downloading
- **WHEN** the default model for photos is not downloaded yet
- **THEN** the settings name it as not ready, and photo search works the simple way

#### Scenario: Removing a provider
- **WHEN** an admin removes the provider the assistant uses
- **THEN** the assistant goes back to its default

#### Scenario: Deleting a model
- **WHEN** the default model photos use is deleted from the server
- **THEN** photo search goes back to simple

## REMOVED Requirements

### Requirement: Sources a capability accepts
**Reason**: Faces now have a way without AI, and duplicates and blurry photos are a capability.
**Migration**: See "What each AI capability accepts".
