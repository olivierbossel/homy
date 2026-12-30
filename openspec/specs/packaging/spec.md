# packaging Specification

## Purpose
Defines how Homy is released and installed, as a Docker image or a single binary, and how an
operator backs it up and restores it.

## Requirements

### Requirement: Single-image deployment
The project SHALL provide a Docker image that serves the API and the web app on one port, and a
compose file that runs it with Postgres.

#### Scenario: Open Homy in a browser
- **WHEN** an operator runs `docker compose up -d` in `deploy/` and opens `http://<host>:8787`
- **THEN** the web app loads, talks to the same origin, and offers to create the first account

#### Scenario: Client-side routes
- **WHEN** a browser requests `/settings` directly
- **THEN** the server answers with the web app's `index.html`, while unknown `/api/*` paths still
  get JSON 404s

### Requirement: Backups
The project SHALL provide a way to back up and restore the database and the stored files together:
`homy-server backup <file>` and `homy-server restore <file>`, which work with the built-in
database and with an external one, and the `deploy/backup.sh` and `deploy/restore.sh` scripts for
the Docker setup.

#### Scenario: Back up and restore
- **WHEN** an operator runs `deploy/backup.sh` and later `deploy/restore.sh <archive>`
- **THEN** the documents, bills and settings are back as they were at backup time

#### Scenario: Back up the single binary
- **WHEN** an operator runs `homy-server backup homy.tar.gz` while the server is stopped or
  running, and later `homy-server restore homy.tar.gz` on a new machine
- **THEN** the new machine serves the same households, documents and settings

#### Scenario: Move from Docker to the single binary
- **WHEN** an operator restores an archive from `deploy/backup.sh` with `homy-server restore`
- **THEN** the built-in database holds the data that was in the Docker database

### Requirement: Safe restores
A restore SHALL refuse an archive made by a newer server, SHALL refuse while a server runs on the
data folder, SHALL never delete the files it replaces (they are moved under
`HOMY_DATA_DIR/backups/`), and SHALL also accept a pre-update backup (a database dump alone) to go
back to the previous version.

#### Scenario: Go back after an update
- **WHEN** an operator stops the server and runs the previous version's
  `homy-server restore <pre-update dump> --replace`
- **THEN** the database is as it was before the update, the files are untouched, and the previous
  version starts on it

### Requirement: Single-binary release
Each release SHALL publish a `homy-server` archive for Linux (x86-64 and arm64, glibc 2.35 or newer), macOS (arm64) and
Windows (x86-64) that contains the built-in database and the web app, with a checksum file. The web app built into the
binary SHALL be served when `HOMY_WEB_DIR` is not set; a set `HOMY_WEB_DIR` SHALL override it. The self-hosting guide
SHALL explain how to run it as a service (systemd, launchd) and how to update it.

#### Scenario: Run the downloaded binary
- **WHEN** an operator downloads the archive for their machine, unpacks it and runs
  `homy-server` with `HOMY_DATA_DIR` set
- **THEN** Homy serves the web app on port 8787 with its own database, without Docker

#### Scenario: Update the binary
- **WHEN** the operator stops the service, replaces `homy-server` with a newer release and starts
  it again
- **THEN** the server backs up and migrates the database, and the households keep their data

### Requirement: Running language models
Homy SHALL run language models on macOS (arm64) and Linux (x86-64 with glibc 2.34 or newer, arm64 with
2.38 or newer) without the operator installing anything, and in the Docker image. On Linux it SHALL use
a graphics card it is allowed to open. Where they can't run, the settings SHALL say why.
`HOMY_LLAMA_SERVER` SHALL replace the program Homy downloads.

#### Scenario: An older system
- **WHEN** Homy runs on arm64 Linux with glibc 2.36
- **THEN** everything else works, and the settings say language models need a newer system

#### Scenario: The operator's own build
- **WHEN** the server starts with `HOMY_LLAMA_SERVER` set to a `llama-server` built for CUDA
- **THEN** language models run with it, and no other is downloaded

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

### Requirement: One port
Browsers, apps, calendar and contact programs and agents SHALL all use the server's one port, which its owner chooses. The
server SHALL listen on no other TCP port that a network can reach.

#### Scenario: What the network sees
- **WHEN** the server runs with its built-in database
- **THEN** the only TCP port it opens to the network is the chosen one

### Requirement: Every platform's server is tested
Each change to the server SHALL build it for every platform it is released for, and SHALL start, back up, stop and
restart it there. A release SHALL be published only when all of them pass.

#### Scenario: A change that breaks Windows
- **WHEN** a change makes the server fail to restart on Windows
- **THEN** the checks fail, and a release of it is not published

### Requirement: Every target built and tested
Each change to what ships SHALL build, from one commit, the server (Linux x86-64 and arm64, macOS arm64, Windows x86-64), Homy
Server on the same systems, the desktop app on Linux, macOS and Windows, and the iOS and Android apps. Each SHALL be tested as
it is installed, against the server of the same build: the server and Homy Server start, answer on their one port, stop and
keep their data; the apps go through their setup, sign in and show Today, on an iPhone, an iPad, an Android phone and an
Android tablet. A failure of any SHALL fail the whole.

#### Scenario: An app that no longer links
- **WHEN** a change breaks the build of the iPhone app only
- **THEN** the checks of that change fail and name the iPhone app

### Requirement: Complete releases
A release SHALL be made by the same builds and tests, and SHALL be published only when all of them passed, with every installer
and a file of checksums. With Apple's signing secrets, the macOS apps SHALL be signed and notarized and the iOS app sent to
TestFlight; without them the release SHALL say which files aren't signed.

#### Scenario: One target fails
- **WHEN** a release's Windows installer fails its test
- **THEN** nothing is published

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
