# Proposal

## Why

Homy holds a household's records for years, so it must be easy to host, easy to update, and
never lose data on an update. Today hosting means Docker or installing Postgres with pgvector
yourself, and an update runs new migrations with no backup, no guard against starting an older
binary on newer data, and no test that upgrades a real database from an earlier release.

## What Changes

- Release builds of `homy-server` carry Postgres 17 with pgvector and the web app. Without
  `DATABASE_URL`, the server runs that Postgres itself (data in `HOMY_DATA_DIR/postgres`).
  With it, nothing changes: Docker and external Postgres keep working.
- Safe updates, in both modes: a database backup before any new migration, all-or-nothing
  migrations, a refusal to run an older server on newer data, and a CI check that upgrades
  databases made by every earlier release.
- `homy-server backup <file>` and `homy-server restore <file>` back up and restore the database
  and stored files in either mode.
- Release archives for Linux (x86-64, arm64) and macOS (arm64, x86-64), with a guide to run
  them as a service (systemd, launchd).

## Non-goals

- Windows servers.
- Replacing Postgres with SQLite.
- Upgrading the built-in Postgres to a new major version (later change; the server refuses
  to start on a data folder made by another major version).
- Bundling ffmpeg, heif-convert or pdftoppm: they stay optional system tools.
- An update button or `homy-server update` command, and update notices (a follow-up change,
  built on this one).

## Capabilities

### New Capabilities
- `embedded-database`: the server runs its own Postgres when no database is configured.
- `updates`: backups before migrations, all-or-nothing migrations, version guards, upgrade
  tests from past releases.

### Modified Capabilities
- `packaging`: single-binary releases with the web app built in, and backup and restore
  commands that don't need Docker.

## Impact

- Server startup, `homy-db` (migration guards, built-in Postgres), new `backup`/`restore`
  commands, `GET /api/instance`.
- Build: cargo features for the Postgres archive and the web app (binary about 35 MB larger);
  new release and upgrade-test CI jobs; self-hosting guide.
