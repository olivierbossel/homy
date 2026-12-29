## MODIFIED Requirements

### Requirement: Info panel
An info panel SHALL describe the selection: for a file, a small preview, its kind, type, size, folder,
space, dates, storage, encryption, whether the member may change it and its path, with a button that
opens it; for a folder, its content and storages; for several items, their count and size; with
nothing selected, the current folder.

#### Scenario: Read only
- **WHEN** a member selects a file in a shared space they only read
- **THEN** the info panel says Read only, and says who the space is shared with

#### Scenario: Open file
- **WHEN** a member clicks Open file in the info panel
- **THEN** the file shows in Quick Look

## REMOVED Requirements

### Requirement: One click opens in Files
**Reason**: A click on a file shows its information, as in Documents.
**Migration**: Replaced by "Clicks in Files".

## ADDED Requirements

### Requirement: Where the info panel shows
A click on a file SHALL show the info panel until it is closed or nothing is selected. Details in
Options SHALL keep it open, then as the member left it. Where there is no room beside the list, a
click SHALL show it in a drawer; in Columns, it SHALL be the last column.

#### Scenario: On a phone
- **WHEN** a member taps a file on a phone
- **THEN** its information shows in a drawer, with a button that opens the file

### Requirement: Clicks in Files
A click or a tap SHALL open a folder and show the information of a file, in the panes, in search results
and in Recents, unless Select mode is on or Shift, Cmd or Ctrl is held. A double click or Enter SHALL
open the file at once, without showing its information first.

#### Scenario: One click
- **WHEN** a member clicks a folder, then a file in it
- **THEN** the folder opens, then the file's information is shown and the file isn't opened

#### Scenario: Two clicks
- **WHEN** a member double-clicks a file
- **THEN** it shows in Quick Look
