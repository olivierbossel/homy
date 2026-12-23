# homy-db

The database layer: the connection pool, the built-in Postgres (`embedded`), the migrations and
the guarded update that applies them (`update`), and the Postgres client programs used for
backups (`tools`).

## Writing a migration

Every installation runs these files in order on its own data, unattended, possibly years after
they were written. They must never lose data or stop halfway.

- **Never edit or delete a migration once it is merged.** Servers refuse a database whose applied
  migrations differ from theirs. Fix a mistake with a new migration.
- **Number it above the last release's highest migration** (`scripts/check-migration-order.sh`,
  run in CI). Use your session's range for work in progress. Releases never go back in numbers.
- **One transaction.** Each file runs in its own transaction, so a failure rolls back completely.
  No `-- no-transaction`, `CREATE INDEX CONCURRENTLY`, `VACUUM`, `ALTER SYSTEM` or
  `CREATE DATABASE` (checked by `tests/migrations_lint.rs`).
- **Expand, then contract.** Add columns as nullable or with a default. Backfill in the migration
  (small tables) or in a background job (large ones). Drop a column or table only in a release
  after the code stopped using it, so the previous version still runs on the database until the
  update is done.
- **Real data is messier than test data.** Write backfills for NULLs, duplicates, empty strings,
  rows from apps that were turned off, and households with no members left. Prefer `ON CONFLICT`
  and `WHERE … IS NULL` to assumptions.
- **Check it against older releases.** `homy-api/tests/it/upgrades.rs` restores the database of each
  past release (`fixtures/releases/`), runs your migration, and checks that no row is lost and
  members can still sign in.

## What the server does on start

`update::run` takes Postgres's migration lock, then:

1. refuses a database with migrations this server doesn't know (a newer server ran) or with a
   changed checksum (an edited migration);
2. does nothing more when nothing is pending;
3. when the database holds a household, writes `HOMY_DATA_DIR/backups/pre-update-….dump`
   first (free space checked; the last `HOMY_UPDATE_BACKUPS`, default 5, are kept). With the
   built-in database a failed backup stops the update; with an external one it is a warning;
4. applies each pending migration in its own transaction and, if one fails, names it and the
   backup.

## The built-in database

With no `DATABASE_URL`, `open` starts Postgres in `HOMY_DATA_DIR/postgres/`: Unix socket only
(no TCP), a generated password, `homy.conf` rewritten on each start and `custom.conf` for local
settings. The programs come from the archive built in with `--features embedded-db`
(`HOMY_PG_ARCHIVE`, made by `scripts/build-pg-runtime.sh`), or from `HOMY_PG_RUNTIME` in
development. `tests/embedded.rs` runs when `HOMY_PG_RUNTIME` is set.
