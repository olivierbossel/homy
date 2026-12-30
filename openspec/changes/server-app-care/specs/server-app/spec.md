## ADDED Requirements

### Requirement: After a crash
When the server stops without being asked and without naming a cause, Homy Server SHALL start it again after 2, 10, then 60
seconds, saying so with a way to start it now or to stop. After the fourth crash it SHALL leave it stopped and say so. Ten
minutes of running SHALL forget earlier crashes. A cause that the server names SHALL never be tried again by itself.

#### Scenario: One crash
- **WHEN** the server crashes while nobody is at the computer
- **THEN** it runs again a few seconds later, with the same data

#### Scenario: Stopped while waiting
- **WHEN** a person stops the server while it waits to start again
- **THEN** it stays stopped

#### Scenario: The disk is full
- **WHEN** the server can't start because the disk is full
- **THEN** it isn't started again by itself

### Requirement: Logs that stay
Homy Server SHALL keep the server's logs in files readable by their owner only, at most 5 of 5 MB, across restarts of the
server and the app. The window SHALL show the latest lines, all of them, warnings and errors, or errors alone, and SHALL
open their folder. When the server failed, the end of the logs SHALL show without opening them.

#### Scenario: After a crash
- **WHEN** the server crashed and the app was opened again since
- **THEN** the logs still show what came before the crash

### Requirement: Backups in the window
Homy Server SHALL list the backups in a folder that the person can change, `backups` in the data folder at first, and those made
before updates, with their date, size and version. It SHALL make one there, check one, restore one, and delete one after a
confirmation. Making and restoring from any other file SHALL stay possible. Only one SHALL be made at a time.

#### Scenario: Check a damaged backup
- **WHEN** a person checks a backup that was cut short
- **THEN** the window says that it can't be restored

#### Scenario: Backups while the server is stopped
- **WHEN** the server is stopped
- **THEN** the list still shows, and a backup can be checked and restored

### Requirement: What a backup doesn't cover
The window SHALL say that a backup on the disk of the data is lost with it, that one made before an update holds the data without
the files, and that files on connected storages are in none.

#### Scenario: The usual folder
- **WHEN** backups go in the data folder
- **THEN** the window says that they are on the same disk, and offers another folder

### Requirement: Updates
Homy Server SHALL look for a new version when it opens, every 6 hours, and when asked, and SHALL only install one signed with
Homy's update key. The server SHALL stop cleanly first and start again after; when installing fails, the version in place SHALL
start again. Where the system installs programs itself (`.deb`), the app SHALL say that a new version exists and open its page.

#### Scenario: A file that isn't signed by Homy
- **WHEN** the downloaded update doesn't match its signature
- **THEN** nothing is installed, and the server goes on

### Requirement: Updates by themselves
Updates SHALL install when a person says so, or by themselves once they turned that on, which is off at first: then only after
ten minutes without any change by a member, and never during a backup or a restore.

#### Scenario: Someone is working
- **WHEN** updates install by themselves and a member saved something 2 minutes ago
- **THEN** the update waits
