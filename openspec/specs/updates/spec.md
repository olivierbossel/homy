# updates Specification

## Purpose
Keep a household's data safe across server updates: every schema change is backed up first,
an update either completes or leaves the data as it was, and older servers never run on newer
data.

## Requirements

### Requirement: Backup before schema changes
Before applying migrations to a database that already has data, the server SHALL write a backup of
the database to `HOMY_DATA_DIR/backups/`, named with the date and the schema versions, and SHALL
keep the last 5 such backups (`HOMY_UPDATE_BACKUPS`, 0 turns it off). It SHALL check there is room
for the backup first.

#### Scenario: Update with new migrations
- **WHEN** an operator replaces the binary with a newer one that has 2 new migrations, and starts it
- **THEN** a backup of the database as it was is written first, then the 2 migrations are applied

#### Scenario: Restart without changes
- **WHEN** the server restarts with no new migration
- **THEN** no backup is written

### Requirement: When the backup fails
With the built-in database a failed backup before migrations SHALL stop the update: the server
SHALL NOT migrate and SHALL exit with the reason. With an external database the server SHALL try
the same backup; when it can't run one (no compatible `pg_dump`), it SHALL log a warning and
continue, since that database's operator owns its backups.

#### Scenario: No room for the backup
- **WHEN** the disk has less free space than the backup needs
- **THEN** the server exits before migrating, saying how much space is missing

### Requirement: All or nothing
Each migration SHALL apply completely or not at all. When a migration fails, the server SHALL
exit without serving requests, naming the migration, the error and the backup written before
it; the database SHALL stay at the last migration that succeeded.

#### Scenario: A migration fails
- **WHEN** migration 0061 fails on an operator's data
- **THEN** the server exits with the error and the backup's path, and the database has every
  migration up to 0060 and nothing of 0061

### Requirement: No older server on newer data
The server SHALL refuse to start when the database has migrations it doesn't know (it was
updated by a newer version), with a message naming the versions and how to go back (a newer
binary, or restoring the backup written before the update). It SHALL also refuse when an
applied migration differs from its copy in the binary.

#### Scenario: Rolling back the binary
- **WHEN** an operator updates to a new version, then starts the previous binary again
- **THEN** the previous binary exits without touching the data, saying the database is newer

### Requirement: One server migrates at a time
When two servers start on the same database at once, only one SHALL apply migrations; the other
SHALL wait for it and then start.

#### Scenario: Two instances start together
- **WHEN** two servers start against one database that needs migrations
- **THEN** each migration is applied once and both servers start

### Requirement: Upgrades are tested from past releases
Each release SHALL be checked, before it ships, by upgrading databases made by earlier
releases (with data in every app) and running the server's tests against them.

#### Scenario: Release check
- **WHEN** a release is built
- **THEN** CI upgrades a database from each of the previous releases to the new schema, and the
  release fails if any upgrade or check fails

### Requirement: Version shown to admins
Installation settings SHALL show the server version, the schema version, whether the database
is built in or external, and the last backup written before an update.

#### Scenario: Check the version
- **WHEN** an installation admin opens Installation
- **THEN** they see the version, the schema version and the last update backup
