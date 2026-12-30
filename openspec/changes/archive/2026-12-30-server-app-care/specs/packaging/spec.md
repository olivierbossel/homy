## ADDED Requirements

### Requirement: Backups listed and checked
`homy-server backups <folder>` SHALL print the backups of a folder as JSON, with their date, size and version, and those made
before updates. `homy-server check-backup <file>` SHALL read a backup whole, without changing anything, and SHALL fail when
it is damaged, isn't a Homy backup, or comes from a newer Homy. Both SHALL work while a server runs or not.

#### Scenario: A backup cut short
- **WHEN** an operator checks an archive whose copy was interrupted
- **THEN** the command fails and says that it can't be read

### Requirement: Signed updates of Homy Server
With the update key, a release SHALL carry signed update files of Homy Server for macOS, Windows and the AppImage, and the list
that the app reads (`server-app.json`). Without the key the release SHALL say that installed apps won't find it.

#### Scenario: No update key
- **WHEN** a release is made without the key
- **THEN** the installers are published, with a warning, and no list
