## MODIFIED Requirements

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

## ADDED Requirements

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
