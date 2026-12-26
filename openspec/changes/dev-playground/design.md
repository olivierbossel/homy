## Decisions
- **A snapshot** is a copy of the database (Postgres' `CREATE DATABASE … TEMPLATE`) and of
  `data-dev/` (cloned, so nearly free on APFS). The API stops while it is copied; the fakes keep
  running and answer the page. The secret key is in `data-dev/`, so both always go together.
- **Restoring** builds the copy next to the current data and swaps it in once complete.
- **Names** are `[a-z0-9_]`, and databases are `<dev database>_snap_<name>`: nothing else can be
  dropped. Two checkouts with their own `HOMY_DEV_DB` don't see each other's.
- **Sessions** made after a snapshot are gone once it is restored: the page gets a new one.
- **Side by side** uses frames. Frames of a page share `sessionStorage`, so each frame's name says
  who it simulates.
- **Outages** concern one household's bot or phone, or one member's mail address, never everyone.
