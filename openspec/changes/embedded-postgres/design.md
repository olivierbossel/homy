# Design

## Context

- `main.rs` reads `DATABASE_URL` (required), connects with `homy_db::connect`, then runs
  `homy_db::migrate` (sqlx `Migrator`, migrations embedded with `sqlx::migrate!`).
- The schema needs the `vector`, `pgcrypto` and `pg_trgm` extensions (`0001_init.sql`), full-text
  search, triggers and `FOR UPDATE SKIP LOCKED` (job queue). Postgres stays.
- The web app is served from `HOMY_WEB_DIR` with `ServeDir`, falling back to `index.html`.
- Deployment today: `Dockerfile` (API + web in one image) and `deploy/compose.yml` with a
  pgvector Postgres; `deploy/backup.sh` / `restore.sh` use `docker compose exec`.
- There are no release tags yet. Migration numbers come from per-session ranges (0040s,
  0050s, 0070s, 0080s), so numbers are not in the order migrations were added.
- CI: `.github/workflows/ci.yml` and `docker.yml`.

## Goals / Non-Goals

**Goals:**
- One file to download and run, with the database and the web app inside.
- An update never loses data and never leaves a half-migrated database.
- Every release proven to upgrade databases from all earlier releases.

**Non-Goals:**
- Postgres major upgrades (designed for below, built later), Windows, self-update.

## Decisions

### Ship our own Postgres + pgvector archive, built into the binary
- The base is the relocatable Postgres 17.x release of `theseus-rs/postgresql-binaries` for each
  target (it already carries OpenSSL, `pgcrypto`, `pg_trgm`, the server headers and
  `pg_config`, with libraries found relative to the binaries), pinned by version and SHA-256,
  with its build provenance attestation checked in CI. Building Postgres and its OpenSSL from
  source per platform was the first plan; a relocatable build with bundled libraries is the hard
  part, and this release already solves it with published provenance.
- CI compiles pgvector (pinned tag) against that base with its `pg_config`, then repacks a
  trimmed archive (`bin/` with `postgres`, `initdb`, `pg_ctl`, `pg_dump`, `pg_restore`, `psql`,
  `pg_upgrade`, `pg_controldata`; `lib/`; `share/`) as `tar.gz`. The archive is cached by
  `(postgres version, pgvector version, target)`.
- The archive is included in the binary with `include_bytes!` behind a
  cargo feature `embedded-db`. On start the server unpacks it once into
  `HOMY_DATA_DIR/postgres/runtime/<archive sha256>/` and checks the hash; a new release with
  new Postgres binaries unpacks next to it, and older runtimes are deleted once the new one
  runs.
- Alternatives: downloading binaries on first start (the `postgresql_embedded` approach) needs
  the network at runtime and trusts a third-party host, and the common prebuilt sets have no
  pgvector. Asking operators to install Postgres is what this change removes.
- We drive the binaries ourselves (`initdb`, `pg_ctl start -w`, `pg_ctl stop -m fast`) in a new
  `homy-db::embedded` module, instead of a wrapper crate, to own the flags and the error
  messages.

### Private by construction
- `initdb` with `--auth-local=scram-sha-256 --auth-host=reject`, `listen_addresses = ''`, and a
  Unix socket in `HOMY_DATA_DIR/postgres/run/`. macOS limits socket paths to about 100 bytes;
  when the path is longer, the socket goes to `$TMPDIR/homy-<hash of data dir>/` (created with
  mode 0700).
- The password is 32 random bytes, generated at `initdb`, stored in
  `HOMY_DATA_DIR/postgres/password` with mode 0600. The connection URL is built from the socket
  directory, so sqlx connects over the socket.

### Lifecycle
- One server per data folder: the server holds an exclusive lock on `HOMY_DATA_DIR/homy.lock`
  while it runs, with either database (so `restore` can tell a server is running in both modes). `serve` refuses when another process holds it; `backup` then uses the running database;
  `restore` refuses.
- Start: if `postmaster.pid` names a live Postgres on this folder (a server killed with
  SIGKILL), stop it with `pg_ctl stop -m fast`, then start ours with Homy's settings. Postgres
  itself refuses to run twice on one folder, which stays the last line of defense.
- Crash or power cut: Postgres replays its WAL on start. `fsync` and `full_page_writes` stay on.
- While running, a watcher checks the Postgres process; if it dies, the server logs it and
  exits non-zero, so systemd or launchd restarts both. A server that keeps serving without its
  database is worse than a restart.
- Stop: on SIGINT/SIGTERM the server stops accepting requests, closes the pool, then runs
  `pg_ctl stop -m fast`.
- Settings for small machines (`shared_buffers = 128MB`, `max_connections = 40` against a pool
  of 20), written to `homy.conf` and included from `postgresql.conf`. Operators may add
  `custom.conf`, included last.
- Refusals before any change: running as root, `PG_VERSION` not our major, folder not writable.

### Postgres versions over time
- Minor releases (17.x): a new runtime folder, same data folder. Nothing else to do.
- Major releases (a later change): the release that moves to 18 also carries the 17 runtime,
  and on first start runs `pg_upgrade` into a new data folder after the usual backup, keeping
  the old folder until the new one has started once. Until then, `PG_VERSION` checks stop a
  mismatched start. Postgres 17 is supported until November 2029.

### Safe migrations, in both modes
- Before `migrate`, compare the binary's migrations with `_sqlx_migrations`:
  - an applied version missing from the binary means a newer server ran: refuse, with the
    versions and the path of the latest update backup;
  - a checksum mismatch means an edited migration: refuse (sqlx checks too; we give the message);
  - nothing pending: start without a backup.
- With pending migrations and a non-empty database (any household row): check free space
  against `pg_database_size` × 1.2, then `pg_dump -Fc` with the bundled `pg_dump` to
  `HOMY_DATA_DIR/backups/pre-update-<date>-<from>-<to>.dump`, keep the last
  `HOMY_UPDATE_BACKUPS` (default 5). External database: the same with the bundled `pg_dump`
  when the server version is ≤ the bundled one; otherwise, or in a build without the bundle,
  a warning.
- Each migration runs in its own transaction (sqlx default). CI rejects migrations marked
  `-- no-transaction` and statements that can't run in one (`CREATE INDEX CONCURRENTLY`,
  `VACUUM`), so a failure always rolls back.
- sqlx takes a Postgres advisory lock while migrating, so two servers never migrate at once;
  a test covers it.
- Ordering rule for releases: a new release may only add migrations numbered above the highest
  migration of the previous release. Parallel ranges are fine within one release. CI checks it
  against the last release tag.
- Migration writing rules, checked in review and documented in `server/crates/homy-db/README`:
  never edit an applied migration; add columns as nullable or with a default; backfill in the
  migration or in a background job; drop columns and tables only one release after the code
  stopped using them (expand, then contract).

### Upgrade tests from every release
- `homy-db/fixtures/releases/<version>.dump`: for each release, a database made by that
  release's binary and filled by a seeding script through the API (a household with members,
  documents, bills, calendars with guests, photos metadata, chores, shopping…).
- A CI job restores each fixture into a fresh Postgres, runs the new server's migrations, then
  runs an upgrade check suite: the server starts, the seeded data is readable through the API,
  and row counts per household are unchanged. The release workflow creates the new fixture
  after tagging. The first release makes the first fixture; until then the job seeds the
  current schema and migrates it from empty, so the job runs from day one.

### Backup and restore commands
- `homy-server backup <file>`: a `tar.gz` with `manifest.json` (server version, schema version,
  date, database mode), `db.dump` (`pg_dump -Fc`, consistent while the server runs) and
  `files.tar`: the files under `HOMY_DATA_DIR` (except `postgres/`, `backups/` and the lock),
  `secret.key` included, without which stored credentials can't be decrypted. This is the
  layout of `deploy/backup.sh` plus the manifest, so one restore path reads both. Files in S3 are not copied; the manifest says so.
  It starts the built-in database itself if the server is stopped.
- `homy-server restore <file>`: refuses while a server runs on the data folder, refuses an
  archive from a newer schema, restores into the built-in database or `DATABASE_URL` (empty, or
  with `--replace`), then the files. Reads archives from `deploy/backup.sh` too (same `db.dump`
  and files layout; the manifest is optional). Files it replaces are moved to
  `backups/before-restore-<date>/`, never deleted. A bare `pg_dump -Fc` file (a pre-update
  backup) restores the database only: that is how an operator goes back to the previous
  version after an update.
- `deploy/backup.sh` and `restore.sh` keep working as they are.

### Web app in the binary
- A cargo feature `embed-web` includes `apps/homy/dist` with `rust-embed` (a build script fails
  when the feature is on and the folder is missing). It serves the same caching headers as
  `ServeDir` and falls back to `index.html`; `HOMY_WEB_DIR` wins when set.

### Releases
- `.github/workflows/release.yml` on a `v*` tag, matrix: `ubuntu-22.04` (x86-64) and
  `ubuntu-22.04-arm` (arm64), for a glibc old enough for current distributions; `macos-14`
  (arm64) and `macos-13` (x86-64). Steps: build or restore the Postgres archive, build the web
  app, `cargo build --release --features embedded-db,embed-web`, run the upgrade job, pack
  `homy-server-<version>-<target>.tar.gz` with `SHA256SUMS`, publish.
- The Docker image keeps its separate Postgres container, and gains `postgresql-client-17`
  (`HOMY_PG_BIN`) so Docker installs also get the pre-update backup.
- `scripts/smoke-binary.sh` checks each release binary: first start, web app served, second
  server refused, `backup` while running, clean stop, restart with the data.
- The release workflow attests the archives' build provenance, then opens a pull request adding
  the release's upgrade fixture.

### Admin view
- A new admin-only `GET /api/instance/about` returns `version`, `schema_version`, `database`
  (`built-in` or `external`) and `last_update_backup` (path and date); Installation shows them.

## Risks / Trade-offs

- **Binary size** (+35 MB compressed): acceptable for a server download; builds without the
  features stay small for Docker and development.
- **Building Postgres per platform** is new CI work and a supply-chain responsibility: build from
  the official source tarballs with checksums, pin versions, cache the result.
- **macOS Gatekeeper** blocks unsigned downloaded binaries. The guide gives the `xattr` step;
  signing and notarization can follow.
- **Security updates** of Postgres now come with Homy releases: a Postgres minor release must
  trigger a Homy release.
- **Backups take time and space** on large databases before each update; space is checked first,
  and `HOMY_UPDATE_BACKUPS=0` turns them off for operators with their own backups.
- **Unknown production data** can still break a migration: all-or-nothing plus the backup make
  that a failed start, not a lost database.
