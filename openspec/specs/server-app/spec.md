# server-app Specification

## Purpose
Defines Homy Server, the desktop app that runs a household's server on a computer with a screen: its first steps, its
window, its tray icon, and how the server lives and stops with it.

## Requirements

### Requirement: The server as an app
Homy Server SHALL be an app for Linux, macOS and Windows that runs `homy-server` without a terminal. Closing its window
SHALL leave the server running with an icon in the menu bar or tray; quitting SHALL stop the server and its database. Only
one SHALL run at a time: opening it again shows its window. The server SHALL never outlive the app.

#### Scenario: Closing the window
- **WHEN** a person closes the window while the server runs
- **THEN** the server goes on, and the icon opens the window again

#### Scenario: The app dies
- **WHEN** the app is killed
- **THEN** the server stops cleanly, and starts again with the app

### Requirement: First steps
The first time, Homy Server SHALL ask for the language, the data folder, the port and who can connect, and whether it
starts with the computer and is reached from anywhere, each with a value that works. It SHALL check the folder (can be
written, free space, already holds a Homy) and the port (taken: it offers a free one) before going on. It SHALL then start
the server and open the browser to create the household.

#### Scenario: A taken port
- **WHEN** another program uses port 8787
- **THEN** the app says so and offers the next free port

#### Scenario: An existing Homy
- **WHEN** a person chooses a folder that already holds a Homy
- **THEN** the app says that it will use it, and its accounts are there once started

### Requirement: The window
The window SHALL show whether the server runs, its addresses, and a QR code and pairing code for the apps. It SHALL let the
person start, stop and restart it, change its options, read its latest logs, back it up to a file and restore one. When the
server can't start it SHALL say why in plain words with what to do. Changing the port, the folder or who can connect SHALL
restart the server after a confirmation. Changing the folder SHALL never move or delete data, and restoring SHALL say what
it replaces before it does.

#### Scenario: Another port
- **WHEN** a person changes the port and confirms
- **THEN** the server restarts there with the same data

#### Scenario: The disk is full
- **WHEN** the server can't start for lack of space
- **THEN** the window says that the disk is full, not a code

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
