## ADDED Requirements

### Requirement: Search in Files
The system SHALL let a member search Files by words: folders and files whose name holds every word,
ignoring case and accents, and, when the Documents app is on, documents whose text matches. Only
items the member may see SHALL be found. A search MAY be limited to a folder and to a kind of item
(folder, image, video, audio, PDF, text, spreadsheet, archive, other). Each result SHALL show where
it is, and documents found by their text SHALL say so.

#### Scenario: Find by name
- **WHEN** a member searches "ete" and a Files folder is named "Été 2026"
- **THEN** the folder is found, with its location

#### Scenario: Find a document by its text
- **WHEN** a member searches a word that is only in the text of a document
- **THEN** the document is found and marked as found in its text

#### Scenario: Private items stay private
- **WHEN** a member searches a word in the name of another member's private file
- **THEN** that file is not found

#### Scenario: Search a folder only
- **WHEN** a member searches within `shared/Files`
- **THEN** only items under that folder are found

### Requirement: Favorites in Files
The system SHALL let each member pin folders and files as favorites, shown at the top of the folder
tree in the order they were pinned. A favorite SHALL follow its item when it is moved or renamed,
and SHALL disappear while the item is in the Trash or the member can no longer see it. Favorites
SHALL be each member's own.

#### Scenario: A moved folder stays pinned
- **WHEN** a member pins a Files folder, then moves it into another folder
- **THEN** the favorite opens the folder at its new place

#### Scenario: Pin a file
- **WHEN** a member opens a pinned file from Favorites
- **THEN** its folder opens with the file selected

### Requirement: Recent files
The system SHALL remember, for each member, the last 50 files they opened, downloaded or uploaded
in Files, and list them newest first with where they are. A member SHALL only record files they
may see.

#### Scenario: An opened file is recent
- **WHEN** a member opens a file in Quick Look, then opens Recents
- **THEN** the file is listed first
