## MODIFIED Requirements

### Requirement: Local models
Installation admins SHALL see a catalog of open models the server can download and run, with what
each can do, its size, its license and whether commercial use is allowed. They SHALL download a
model (checked against its SHA-256, with progress), test it, and delete it. Households SHALL choose
among them, for what each can do. Deleting a model SHALL put what used it in every household back
to its default. Only installation admins SHALL manage models.

#### Scenario: Download and use
- **WHEN** an admin downloads a model and it finishes
- **THEN** it is ready, and a household admin can choose it for a capability it serves

#### Scenario: Checksum mismatch
- **WHEN** a downloaded file does not match its SHA-256
- **THEN** the model is marked failed with the error, and no file is left behind

#### Scenario: Not downloaded
- **WHEN** a household admin who is not an installation admin chooses a model that is not downloaded
- **THEN** the request is rejected with 400

#### Scenario: Deleting a model in use
- **WHEN** an admin deletes a model a household uses
- **THEN** that capability goes back to its default in that household

#### Scenario: Not an admin
- **WHEN** someone who is not an installation admin lists or downloads models
- **THEN** the request is rejected with 403

## ADDED Requirements

### Requirement: Default models download by themselves
The server SHALL download the catalog's default models in the background when it starts, and SHALL
try again, less and less often, while a download fails. It SHALL NOT download a default an admin
deleted until they ask for it, nor any when `HOMY_MODEL_AUTO_DOWNLOAD` is off.

#### Scenario: First start
- **WHEN** a new server starts with internet access
- **THEN** the default models are downloaded with no action from anyone

#### Scenario: Deleted default
- **WHEN** an admin deletes a default model and the server restarts
- **THEN** it is not downloaded again
