## MODIFIED Requirements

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
