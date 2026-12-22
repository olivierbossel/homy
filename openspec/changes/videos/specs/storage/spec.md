## MODIFIED Requirements

### Requirement: Readable layout
Files on a connected storage SHALL be stored under readable paths below the storage's folder,
grouped by space first and app second: `<space>/Photos/<album>/<sub-album…>/<name>` for a photo
filed in an album, `<space>/Photos/<year>/<month>/<name>` for other photos,
`<space>/Documents/<folders>/<title>.<ext>`, `<space>/Inbox/<name>`, where `<space>` is `shared`
for the Family space or the member's name (`<name> (member)` for a member named "shared");
`.homy/thumbs/…` for thumbnails, video posters and playable copies of videos, and
`shared/Other/<name>` otherwise. A Live Photo's motion SHALL sit next to its still, under its own
name. A photo SHALL use its album
path only when every album on it is in the Family space or the photo owner's own space. Names
SHALL be cleaned of characters storages refuse, and a taken name SHALL get " (2)", " (3)"… Homy
SHALL never overwrite a file it didn't write. Files already on a storage SHALL move to this
layout, and SHALL move again when their album is renamed, moved or deleted.

#### Scenario: A photo in a readable folder
- **WHEN** photos are routed to a storage and a photo is added to the Family space
- **THEN** it appears at `shared/Photos/<year>/<month>/<file name>` and the app still shows it

#### Scenario: A photo in an album folder
- **WHEN** a Family photo taken in May 2025 is filed in Trips with `%year/%month`
- **THEN** it moves to `shared/Photos/Trips/2025/05/<file name>`, and to
  `shared/Photos/Voyages/2025/05/` once Trips is renamed Voyages

#### Scenario: Another member's album name
- **WHEN** a Family photo is filed in Ana's private album
- **THEN** it stays in `shared/Photos/<year>/<month>/`

#### Scenario: A member's own files
- **WHEN** Ana Keller adds a document to her own space and documents are routed to a storage
- **THEN** it appears under `Ana Keller/Documents/`

#### Scenario: Rename follows
- **WHEN** a document on a storage is renamed or filed in another folder
- **THEN** its file is moved to the new path and the old path is gone

#### Scenario: Same name twice
- **WHEN** two documents get the same path
- **THEN** the second is stored with " (2)" before its extension

#### Scenario: A Live Photo on a storage
- **WHEN** a Live Photo `IMG_0002` is routed to a storage
- **THEN** `IMG_0002.png` and `IMG_0002.MOV` are in the same month folder
