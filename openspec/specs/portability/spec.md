# portability Specification

## Purpose
Lets members take their data out of Homy and bring it into another household, including what a
former member left behind.

## Requirements

### Requirement: Export my data
A member SHALL be able to export their data as a `.homy` archive, built in the background. By
default it SHALL hold the items in their own space and the items they created in the Family and
shared spaces they see; the member MAY choose to include every item they can see. The archive
SHALL hold the files behind exported documents and photos, each once.

#### Scenario: A member exports their own data
- **WHEN** a member exports with the default scope
- **THEN** the archive holds their private documents and photos with their files, their own lists, events and contacts, and what they added to Family, and nothing another member keeps private

### Requirement: What an archive leaves out
An archive SHALL NOT hold secrets (mailbox passwords, calendar, storage and bank connections,
tokens, channel links, AI keys) nor any item the member cannot see.

#### Scenario: No secrets
- **WHEN** a member with a connected mailbox exports
- **THEN** the archive holds no mailbox, password or token

### Requirement: Getting an archive
An archive SHALL be downloaded through a link with a secret key that only the member who asked for
it is given, and SHALL expire after 7 days.

#### Scenario: Someone else's archive
- **WHEN** another member asks for an archive that is not theirs, without its key or with a wrong one
- **THEN** the server answers 404, and the member's list of exports doesn't show it

### Requirement: Import data
A member SHALL be able to import a `.homy` archive into their current household. Every imported
item SHALL get a new id with references between items kept. Items SHALL go to the member's own
space or, for the owner and admins who ask for it, to the Family space; each shared space of the
archive SHALL become a new shared space with only the importer in it, under the same name.

#### Scenario: Starting a new household
- **WHEN** a member creates their own household and imports their archive into Family
- **THEN** their documents, photos, calendars, contacts, lists, accounts and bills are there, with the same counts, and documents and photos are indexed again

#### Scenario: Shared spaces survive
- **WHEN** the archive held a shared space named "Gift ideas"
- **THEN** the importer has a shared space "Gift ideas" with the items that were in it

### Requirement: Import quota and report
Imported files SHALL be stored again and count against the importer's quota; an import that would
exceed it SHALL be refused before anything is written. Items of apps that are turned off SHALL be
imported and stay hidden until the app is on. The import SHALL report what it imported per kind
and what it skipped and why.

#### Scenario: Over quota
- **WHEN** the archive's files exceed the importer's storage quota
- **THEN** the import fails with a message saying so and no item is created

### Requirement: Export for a former member
The household owner SHALL be able to export what a former member left in their personal space, to
hand it to them, before moving it to Family or deleting it.

#### Scenario: The owner exports a former member's space
- **WHEN** the owner exports a former member's space
- **THEN** the archive holds that space's items and files, and nothing else
