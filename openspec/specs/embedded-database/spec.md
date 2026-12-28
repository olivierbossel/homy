# embedded-database Specification

## Purpose
Let an operator run Homy as one program: when no database is configured, the server runs and
looks after its own Postgres, keeping its data in Homy's data folder.

## Requirements

### Requirement: Built-in database
A server built with the built-in database SHALL start its own Postgres (with pgvector) when
`DATABASE_URL` is not set, keep its data in `HOMY_DATA_DIR/postgres`, and connect to it. With
`DATABASE_URL` set, the server SHALL use that database and SHALL NOT start one. A server built
without it SHALL keep requiring `DATABASE_URL`.

#### Scenario: First start
- **WHEN** an operator runs `homy-server` with only `HOMY_DATA_DIR` set, on an empty folder
- **THEN** the server creates the database, applies the migrations, and serves the web app that
  offers to create the first account

#### Scenario: Restart keeps the data
- **WHEN** the server stops and starts again on the same data folder
- **THEN** the households, documents and settings are there as before

#### Scenario: External database
- **WHEN** `DATABASE_URL` points at a Postgres server
- **THEN** the server uses it and no Postgres process is started

### Requirement: The database stays private
The built-in Postgres SHALL accept connections only from the same machine: it SHALL NOT be reachable from a network, and
its password SHALL be generated on first start and kept in the data folder, readable only by the user running Homy.
It SHALL be reached through a Unix socket, or on Windows through a free port of 127.0.0.1.

#### Scenario: No network access
- **WHEN** another machine on the network tries to reach the built-in Postgres
- **THEN** there is no port to connect to

#### Scenario: Another account of a Windows computer
- **WHEN** another user of the computer opens the data folder
- **THEN** they can't read the database's files nor its password

### Requirement: The database follows the server
The server SHALL stop its Postgres cleanly when it exits (on SIGINT or SIGTERM), and SHALL start
cleanly after a crash or a power cut, letting Postgres recover from its write-ahead log. A
Postgres left running by a server that was killed SHALL be stopped or reused on the next start,
never run twice on the same folder.

#### Scenario: Stop
- **WHEN** the operator stops the service
- **THEN** Postgres shuts down cleanly before the server exits

#### Scenario: Power cut
- **WHEN** the machine loses power while the server runs, and starts again
- **THEN** the server starts, and committed data is intact

### Requirement: Clear refusals
The server SHALL refuse to start the built-in database, with a message saying what to do, when:
- it runs as root (Postgres refuses to);
- the data folder was made by another major version of Postgres;
- the data folder is not writable or the disk is full.

#### Scenario: Another major version
- **WHEN** the data folder was made by Postgres 16 and the server carries Postgres 17
- **THEN** the server exits before changing anything, naming both versions and the upgrade guide
