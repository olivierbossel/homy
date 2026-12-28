## ADDED Requirements

### Requirement: Backups while the server runs
A backup SHALL succeed while the server writes to its data folder. Each file SHALL be in the archive as long as it was
when its copy began, and a file deleted since SHALL be left out.

#### Scenario: A file grows during the backup
- **WHEN** a file in the data folder grows while `homy-server backup` copies it
- **THEN** the backup completes, and every other file in it can be restored

### Requirement: One version
The server and every app SHALL carry the same version, and a release SHALL stop when its tag is not that version.

#### Scenario: A forgotten file
- **WHEN** one app's version differs from the server's
- **THEN** the checks fail and name the file

#### Scenario: A wrong tag
- **WHEN** the tag `v1.3.0` is pushed while the files say `1.2.0`
- **THEN** nothing is published
