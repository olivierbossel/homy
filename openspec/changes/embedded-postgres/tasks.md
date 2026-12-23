# Tasks

## 1. Server: safe migrations (both modes)

- [x] 1.1 `homy-db`: compare the binary's migrations with `_sqlx_migrations` before migrating;
      refuse on unknown applied versions or checksum mismatch, with clear messages
- [x] 1.2 Pre-update backup: free-space check, `pg_dump -Fc` to `HOMY_DATA_DIR/backups/`,
      keep `HOMY_UPDATE_BACKUPS` (default 5); stop on failure (built-in), warn (external)
- [x] 1.3 On a failed migration, exit naming the migration, the error and the backup path
- [x] 1.4 CI lint: no `-- no-transaction` migrations, no `CREATE INDEX CONCURRENTLY` / `VACUUM`;
      new migrations numbered above the last release's highest
- [x] 1.5 `server/crates/homy-db/README.md`: migration writing rules (expand, then contract)

## 2. Server: built-in Postgres

- [x] 2.1 CI job building the Postgres 17 + pgvector archive per target from pinned, checksummed
      sources; cached
- [x] 2.2 Cargo feature `embedded-db`: include the archive; unpack into
      `postgres/runtime/<sha256>/`, verify, delete old runtimes after a good start
- [x] 2.3 `homy-db::embedded`: initdb (scram, socket only, generated password 0600), start,
      stop, stale postmaster handling, socket path fallback on macOS
- [x] 2.4 Refusals: root, other `PG_VERSION` major, unwritable folder or full disk
- [x] 2.5 Watcher: exit when Postgres dies; clean stop on SIGINT/SIGTERM
- [x] 2.6 `homy.conf` settings for small machines; `custom.conf` included last
- [x] 2.7 `main.rs` / `config.rs`: no `DATABASE_URL` + feature on → built-in database

## 3. Server: backup, restore, web app, admin view

- [x] 3.1 `homy-server backup <file>`: manifest, `db.dump`, local files, `secret.key`
- [x] 3.2 `homy-server restore <file>`: refuse while running or newer schema; `--replace`;
      reads `deploy/backup.sh` archives
- [x] 3.3 Cargo feature `embed-web` with `rust-embed`; same caching and `index.html` fallback;
      `HOMY_WEB_DIR` overrides
- [x] 3.4 `GET /api/instance/about`: version, schema version, database mode, last update backup;
      `pnpm gen:api`

## 4. App

- [x] 4.1 Installation settings show version, schema version, database mode and last update
      backup (core hook, EN/FR strings)

## 5. Release and docs

- [x] 5.1 `.github/workflows/release.yml`: matrix (Linux x86-64/arm64 on ubuntu-22.04, macOS
      arm64/x86-64), archives with `SHA256SUMS`
- [x] 5.2 `docs/self-hosting.md`: single binary install, systemd unit and launchd plist, updating,
      backup and restore, moving from Docker, macOS Gatekeeper step
- [x] 5.3 `.env.example` / `deploy/.env.example`: `HOMY_UPDATE_BACKUPS`

## 6. Tests

- [x] 6.1 Integration tests: unknown applied migration refused; edited migration refused; backup
      written only when migrations are pending; failed migration rolls back and names the backup;
      two servers migrating at once
- [x] 6.2 Built-in database tests (feature on): first start, restart keeps data, killed server
      then restart, no TCP listener, refusal on another `PG_VERSION`
- [x] 6.3 Backup/restore round trip into a fresh data folder, and from a `deploy/backup.sh` archive
- [x] 6.4 Upgrade job: seeding script through the API; restore each
      `fixtures/releases/*.dump`, migrate, run the upgrade checks (data readable, counts
      unchanged); from-empty fallback until the first release
- [x] 6.5 e2e (`e2e/`): an installation admin sees the version, schema version and database mode
      in Installation; a member doesn't see Installation
