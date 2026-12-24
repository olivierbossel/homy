## 1. Data
- [x] 1.1 Migration 0122: `file_shares`

## 2. Server
- [x] 2.1 `files_share`: create, list (with status), revoke, decide, open, unlock, views
- [x] 2.2 Management routes; public routes (`/s/{token}`, unlock, tree, content, thumbnail, zip)
- [x] 2.3 Integration tests: folder bounds, moves, Trash, revoke; password, expiry, downloads;
      members, managers and children

## 3. Client
- [x] 3.1 Hooks (`useFilesShares`, `useFilesShareOps`, visitor hooks), EN/FR strings
- [x] 3.2 Share dialog and "Share link…" in Files menus
- [x] 3.3 Settings → Shared links
- [x] 3.4 Public page `/s/$token`

## 4. Checks
- [x] 4.1 e2e: share a folder with a password, open it as a visitor, stop it; a child's link approved
