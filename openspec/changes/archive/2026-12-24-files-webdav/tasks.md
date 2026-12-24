## 1. Server
- [x] 1.1 `routes/dav_files.rs`: PROPFIND, GET/HEAD, PUT, MKCOL, DELETE, COPY, MOVE, PROPPATCH, LOCK/UNLOCK
- [x] 1.2 `files_ops::overwrite` (in place for Files-area files)
- [x] 1.3 App password routes under `/files`
- [x] 1.4 Integration tests: listing, upload, overwrite, folders, move/copy, delete to Trash,
      read-only spaces, private spaces, guests, desktop clutter

## 2. Client
- [x] 2.1 Hooks and EN/FR strings
- [x] 2.2 "Connect a computer" dialog in Files

## 3. Checks
- [x] 3.1 e2e: create an app password and see the address
