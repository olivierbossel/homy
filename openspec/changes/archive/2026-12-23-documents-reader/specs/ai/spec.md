## MODIFIED Requirements

### Requirement: AI choice per capability
Each AI capability SHALL be set separately to the server default, one of the household's providers,
a model downloaded to the server, or off. The capabilities are:
- the assistant and reading (`chat`)
- document search (`embeddings`)
- text in scans (`document_text`)
- photo search
- things and animals
- photo descriptions
- documents among photos
- faces

Each capability SHALL accept only the sources it can use; faces SHALL accept only local models or
off. A local model SHALL serve a capability only when it is able to; for `document_text`, that is an
OCR model. Chat, embeddings and text in scans SHALL default to the server default; photo analysis
SHALL be off until an admin chooses. A capability whose provider is removed SHALL go back to its
default.

#### Scenario: Faces stay on the server
- **WHEN** an admin sets faces to a provider
- **THEN** the request is rejected with 400

#### Scenario: Embeddings need an embedding model
- **WHEN** an admin sets document search to Claude, or to a compatible server without an embedding model
- **THEN** the request is rejected with 400

#### Scenario: Removing a provider
- **WHEN** an admin removes the provider the assistant uses
- **THEN** the assistant goes back to the server default

#### Scenario: Reading scans on the server
- **WHEN** an admin sets text in scans to a downloaded PaddleOCR model
- **THEN** documents are read with it and no image is sent to a provider for its text
