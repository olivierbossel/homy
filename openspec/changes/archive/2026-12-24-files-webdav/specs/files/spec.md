## ADDED Requirements

### Requirement: Files over WebDAV
The system SHALL serve Files over WebDAV at `/dav/files/`, with the same paths, the same access and
the same operations as the app, to members signing in with their email and an app password. A
member SHALL list, read, upload, make folders, rename, move, copy and delete (to the Trash) what
they could in the app, and SHALL be refused (403) what the app refuses. Saving over a Files-area
file SHALL replace its content in place. Files desktops write for themselves (`._*`, `.DS_Store`,
`Thumbs.db`, `desktop.ini`) SHALL NOT be stored. Guests SHALL be refused.

#### Scenario: Mount and list
- **WHEN** a member opens `/dav/files/shared/` with PROPFIND
- **THEN** Photos, Documents and Files are listed as folders

#### Scenario: Save a file
- **WHEN** a member PUTs a file to `/dav/files/shared/Files/plan.txt`, then PUTs it again
- **THEN** the Files area holds one `plan.txt` with the new content, and the Trash is empty

#### Scenario: Read-only space
- **WHEN** a member with read-only access to a space PUTs a file there
- **THEN** the answer is 403

#### Scenario: Private files
- **WHEN** a member asks for another member's private folder
- **THEN** the answer is 404

### Requirement: Connect a computer
The Files page SHALL show how to mount Files on a computer: the WebDAV address, the member's
email, short instructions for Mac, Windows and Linux, and the member's app passwords, which the
member SHALL be able to create (shown once) and revoke.

#### Scenario: A new app password
- **WHEN** a member creates an app password named after their laptop
- **THEN** its secret is shown once, and the laptop is listed with the other app passwords
