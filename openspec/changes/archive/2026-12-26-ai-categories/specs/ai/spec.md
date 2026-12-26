## MODIFIED Requirements

### Requirement: AI choice per capability
Each AI capability SHALL be set separately to the operator's provider, one of the household's
providers (with its own model or another one of that service), a model downloaded to the server, the
simple way without AI, or off. The capabilities are:
- photos: visual analysis (`photo_vision`: search by description, things and animals, documents among
  photos), faces (`faces`) and descriptions (`photo_captions`)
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

### Requirement: Sources a capability accepts
Each AI capability SHALL accept only the sources it can use. Faces SHALL accept only local models or
off. Search, reading and sorting SHALL accept simple but not off, since their way without AI is
always there; the assistant SHALL accept off but not simple. The operator's provider SHALL be
accepted only when it is set up and can do it. A local model SHALL serve a capability only when it
is able to; for `document_text`, that is an OCR model.

#### Scenario: Faces stay on the server
- **WHEN** an admin sets faces to a provider
- **THEN** the request is rejected with 400

#### Scenario: Embeddings need an embedding model
- **WHEN** an admin sets document search to Claude, or to a compatible server without an embedding model
- **THEN** the request is rejected with 400

#### Scenario: No simple faces
- **WHEN** an admin sets faces to simple
- **THEN** the request is rejected with 400

#### Scenario: No operator's provider
- **WHEN** the server has no provider set up and an admin sets the assistant to it
- **THEN** the request is rejected with 400

### Requirement: Default AI choices
Until the household chooses, a capability SHALL use the first of these that can do it:
1. the operator's provider when it is set up, for reading documents, document search, sorting and the
   assistant only
2. the server's default local model for it
3. the simple way, or off for faces and the assistant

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

#### Scenario: Still downloading
- **WHEN** the default model for photos is not downloaded yet
- **THEN** the settings name it as not ready, and photo search works the simple way

#### Scenario: Removing a provider
- **WHEN** an admin removes the provider the assistant uses
- **THEN** the assistant goes back to its default

#### Scenario: Deleting a model
- **WHEN** the default model photos use is deleted from the server
- **THEN** photo search goes back to simple

### Requirement: Choices by kind
Household settings → AI SHALL show the capabilities in three categories (Photos, Documents,
Assistant) and, for each, where it is done: without AI, on this server (its models, or a provider on
the household's network), online, or off. Choosing a place SHALL use its recommended model or service.
When a place has several, the household SHALL be able to pick among them, the recommended one named as
such; every local model of the catalog that suits the capability SHALL be there, with its download
size when it is not on the server and its progress while it downloads. An installation admin who picks
one that is missing SHALL start its download. A place where nothing is set up SHALL offer to add a
provider. Each capability SHALL name the online service Homy recommends for it, and when it is done
online SHALL say what is sent and to whom.

#### Scenario: Nothing set up
- **WHEN** the owner chooses online for photo descriptions with no provider
- **THEN** they are asked to add one, and descriptions stay as they were until they do

#### Scenario: Picking a missing model
- **WHEN** an installation admin picks a model that is not on the server
- **THEN** it downloads, and the capability uses it once it is there

## ADDED Requirements

### Requirement: What a new provider is used for
After a provider is added in Household settings → AI, Homy SHALL list the capabilities it can serve
with what each uses now and, for an online one, what would be sent. The ones it is recommended for
SHALL be ticked; for a provider at home, those SHALL be reading documents, document search, sorting
and the assistant. Nothing SHALL change until the admin confirms.

#### Scenario: Not now
- **WHEN** the owner adds Claude and answers "Not now"
- **THEN** Claude is listed as a provider and no capability uses it

#### Scenario: Confirming
- **WHEN** the owner adds Claude and confirms the ticked ones
- **THEN** those use Claude with the model recommended for each, and photos stay on the server
