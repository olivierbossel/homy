## ADDED Requirements

### Requirement: Local models
Installation admins SHALL see a catalog of open models the server can download and run, with what
each can do, its size, its license and whether commercial use is allowed. They SHALL download a
model (checked against its SHA-256, with progress), test it, and delete it. Households SHALL choose
only among downloaded models, for what each can do. Deleting a model SHALL turn off what used it in
every household. Only installation admins SHALL manage models.

#### Scenario: Download and use
- **WHEN** an admin downloads a model and it finishes
- **THEN** it is ready, and a household admin can choose it for a capability it serves

#### Scenario: Checksum mismatch
- **WHEN** a downloaded file does not match its SHA-256
- **THEN** the model is marked failed with the error, and no file is left behind

#### Scenario: Not downloaded
- **WHEN** a household chooses a model that is not downloaded
- **THEN** the request is rejected with 400

#### Scenario: Deleting a model in use
- **WHEN** an admin deletes a model a household uses
- **THEN** that capability turns off in that household

#### Scenario: Not an admin
- **WHEN** someone who is not an installation admin lists or downloads models
- **THEN** the request is rejected with 403
