## 1. Server
- [x] 1.1 Migration 0101: `data_exports`, `data_imports`
- [x] 1.2 `portable::tables`: registry of exported tables, order, references, files, users, dropped columns
- [x] 1.3 Export job: row selection by scope, children, files, manifest, zip on disk, expiry sweep
- [x] 1.4 Import job: manifest check, quota check, id map, space mapping, column intersection, files, indexing
- [x] 1.5 Routes: create/list/download/delete exports, create/list imports, former-space export; `pnpm gen:api`

## 2. Client
- [x] 2.1 Core hooks and EN/FR strings
- [x] 2.2 Settings → You → Your data: export (scope, progress, download), import (upload, target, summary)
- [x] 2.3 Members → Left by former members: Export

## 3. Tests
- [x] 3.1 Server: round trip into a second household (counts, files, references, shared spaces, no secrets), quota refusal, someone else's archive 404, former member export
- [x] 3.2 e2e: export from one household and import into a new one in the UI
