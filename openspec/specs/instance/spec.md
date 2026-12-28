# instance Specification

## Purpose
Defines what the admins of a Homy installation control across its households, such as who may
join, local models and connected services, without access to a household's content.

## Requirements

### Requirement: Installation admins
The first account of an installation SHALL administer it. Accounts listed in `HOMY_ADMIN_EMAILS`
SHALL become admins when they register or sign in. Admins SHALL be able to grant and take away admin
rights, and the installation SHALL keep at least one admin.

#### Scenario: First account
- **WHEN** the first person registers on a fresh installation
- **THEN** `GET /api/me` says `is_admin: true`

#### Scenario: Last admin
- **WHEN** the only admin takes away their own admin rights
- **THEN** the response is 400

#### Scenario: Not an admin
- **WHEN** a user who is not an admin calls any `/api/instance` route
- **THEN** the response is 403, and the app shows no "Installation" entry

### Requirement: Installation settings
Admins SHALL choose who can create an account (anyone, or only with an invite code) and who can
create a household (anyone signed in, or only admins). Until set, signup SHALL follow
`HOMY_ALLOW_SIGNUP`. `GET /api/health` SHALL say whether signup is open and whether no account
exists yet.

#### Scenario: Invite only
- **WHEN** signup is invite only and someone registers without a code
- **THEN** the response is 403, and the register screen asks for an invite code instead of a household name

#### Scenario: Only admins create households
- **WHEN** household creation is limited to admins and a member calls `POST /api/households`
- **THEN** the response is 403 and the user menu offers only "Join with a code…"

### Requirement: Installation overview
Admins SHALL see every household with its owner, number of members, storage used, number of apps
and creation date, and every user with their number of households, never a household's content.
Admins SHALL be able to delete a household after typing its name.

#### Scenario: Delete from the admin area
- **WHEN** an admin deletes a household from the admin area
- **THEN** it disappears from the list and its members no longer have it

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

### Requirement: Connected services
Installation admins SHALL:
- set an OAuth client (id, secret, and a tenant for Microsoft) for Google and Microsoft;
- see the redirect URI to register;
- remove a client;
- turn each catalog provider and each of its services on or off.

The secret SHALL never be returned. Non-admins SHALL get 403.

#### Scenario: Configure Google
- **WHEN** an admin saves a Google client id and secret
- **THEN** members see Google when connecting an account
- **AND** reading the settings returns the client id but not the secret

#### Scenario: Not an admin
- **WHEN** a member who isn't an installation admin saves a client
- **THEN** the server answers 403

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

### Requirement: Log settings
Installation admins SHALL choose how many days logs are kept (1 to 365, 30 by default) and the disk
space they may take (1 GB by default). They SHALL be able to record everything for up to 24 hours, for
the installation or one household, after which the server goes back to normal by itself.

#### Scenario: Shorter retention
- **WHEN** an admin sets the retention to 7 days
- **THEN** older days are forgotten and their disk space is given back

#### Scenario: Out of range
- **WHEN** an admin sets the retention to 400 days
- **THEN** the response is 400

### Requirement: Installation tabs in the address
The Installation page SHALL keep the tab on screen in its address, and SHALL never leave the tab an admin chose.

#### Scenario: Reload
- **WHEN** an admin opens Households from Logs and reloads the page
- **THEN** Households is still open
