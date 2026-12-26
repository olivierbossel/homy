## MODIFIED Requirements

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
Chat, embeddings and text in scans SHALL default to the server default; photo search, photo
descriptions and documents among photos SHALL default to simple; things and animals and faces SHALL
be off until an admin chooses. A capability whose provider or model is removed SHALL go back to its
default.

#### Scenario: Removing a provider
- **WHEN** an admin removes the provider the assistant uses
- **THEN** the assistant goes back to the server default

#### Scenario: Deleting a model
- **WHEN** the model photo search uses is deleted from the server
- **THEN** photo search goes back to simple

## ADDED Requirements

### Requirement: Choices by kind
Household settings → AI SHALL group what a capability can use: without AI, local models (downloaded
to the server, or a provider on the household's network) and online services. A kind with nothing to
choose SHALL say so, and a photo capability that lacks a model or a provider SHALL link to where an
admin gets one.

#### Scenario: Nothing set up
- **WHEN** the owner opens the choices of photo descriptions with no provider
- **THEN** they can choose simple or off, online services says none is added, and the row offers to
  add a provider
