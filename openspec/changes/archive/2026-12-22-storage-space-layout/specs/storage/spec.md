## MODIFIED Requirements

### Requirement: Readable layout
Files on a connected storage SHALL be stored under readable paths below the storage's folder,
grouped by space first and app second: `<space>/Photos/<year>/<month>/<name>`,
`<space>/Documents/<folders>/<title>.<ext>`, `<space>/Inbox/<name>`, where `<space>` is `shared`
for the Family space or the member's name (`<name> (member)` for a member named "shared");
`.homy/thumbs/…` for thumbnails, and `shared/Other/<name>` otherwise. Names SHALL be cleaned of
characters storages refuse, and a taken name SHALL get " (2)", " (3)"… Homy SHALL never overwrite
a file it didn't write. Files already on a storage SHALL move to this layout.

#### Scenario: A photo in a readable folder
- **WHEN** photos are routed to a storage and a photo is added to the Family space
- **THEN** it appears at `shared/Photos/<year>/<month>/<file name>` and the app still shows it

#### Scenario: A member's own files
- **WHEN** Ana Keller adds a document to her own space and documents are routed to a storage
- **THEN** it appears under `Ana Keller/Documents/`

#### Scenario: Rename follows
- **WHEN** a document on a storage is renamed or filed in another folder
- **THEN** its file is moved to the new path and the old path is gone

#### Scenario: Same name twice
- **WHEN** two documents get the same path
- **THEN** the second is stored with " (2)" before its extension
