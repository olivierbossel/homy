## ADDED Requirements

### Requirement: Folder of a space
Each space the API lists SHALL say its folder in Files paths, on connected storages and on a mounted
drive (`shared`, `Ana`, `spaces/Parents`), so that an app can name the space of any path.

#### Scenario: Name a path
- **WHEN** the app shows where `spaces/Parents/Files/will.txt` is
- **THEN** it finds the space whose folder is `spaces/Parents` and shows Parents › Files
