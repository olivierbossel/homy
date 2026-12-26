## ADDED Requirements

### Requirement: Translation setting
Translation (`translation`) SHALL be an AI capability of the documents category. It SHALL accept a
language model on this server, the operator's provider, one of the household's providers, or off, and
SHALL NOT accept simple, since there is no translation without AI. Until the household chooses, it SHALL
use the operator's provider when it is set up, else the server's default language model when there is
one, else be off. Homy SHALL recommend Claude for it online. Translating a document SHALL count as one
use of AI of the member who asked, whatever its length.

#### Scenario: No way without AI
- **WHEN** an admin sets translation to simple
- **THEN** the request is rejected with 400

#### Scenario: On the server
- **WHEN** an admin sets translation to a language model on the server and a member translates a document
- **THEN** the document's text is sent to no provider

#### Scenario: Not set up
- **WHEN** the server has no provider and no language model, and the household chose nothing
- **THEN** translation is off, and the settings say so

## MODIFIED Requirements

### Requirement: AI choice per capability
Each AI capability SHALL be set separately to the operator's provider, one of the household's
providers (with its own model or another one of that service), a model downloaded to the server, the
simple way without AI, or off. The capabilities are:
- photos: visual analysis (`photo_vision`: search by description, things and animals, documents among
  photos), faces (`faces`), descriptions (`photo_captions`), and duplicates and blurry photos
  (`photo_quality`)
- documents: text in scans (`document_text`), reading bills, documents and bank statements
  (`document_reading`), search by meaning (`embeddings`), sorting transactions (`sorting`) and
  translation (`translation`)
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
1. the operator's provider when it is set up, for reading documents, document search, sorting,
   translation and the assistant only
2. the server's default local model for it, except for duplicates and blurry photos
3. the simple way, or off for translation and the assistant

Photos, scans and voices SHALL NOT go to the operator's provider unless the household chooses it.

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

#### Scenario: Speaking out of the box
- **WHEN** a household that chose nothing speaks to the assistant once the default models are here
- **THEN** the server writes it down itself, even when the operator set up OpenAI

### Requirement: What a new provider is used for
After a provider is added in Household settings → AI, Homy SHALL list the capabilities it can serve
with what each uses now and, for an online one, what would be sent. The ones it is recommended for
SHALL be ticked; for a provider at home, those SHALL be reading documents, sorting,
translation and the assistant. Nothing SHALL change until the admin confirms.

#### Scenario: Not now
- **WHEN** the owner adds Claude and answers "Not now"
- **THEN** Claude is listed as a provider and no capability uses it

#### Scenario: Confirming
- **WHEN** the owner adds Claude and confirms the ticked ones
- **THEN** those use Claude with the model recommended for each, and photos stay on the server

### Requirement: What each AI capability accepts
Each AI capability SHALL accept only the sources it can use. Faces SHALL accept only simple,
local models or off; duplicates and blurry photos only simple or local models. Search, reading,
sorting, voice, and duplicates and blurry photos SHALL NOT accept off, since their way without AI is
always there; translation and the assistant SHALL accept off but not simple. The operator's provider SHALL be
accepted only when it is set up and can do it. A local model SHALL serve a capability only when it
is able to; for `document_text`, that is an OCR model, for `embeddings` a text model, and for `voice`
a speech model. Voice SHALL accept only OpenAI and compatible servers as providers, and use their
speech model unless another is chosen.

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

#### Scenario: Voice needs a service that listens
- **WHEN** an admin sets voice to Claude or Ollama
- **THEN** the request is rejected with 400
