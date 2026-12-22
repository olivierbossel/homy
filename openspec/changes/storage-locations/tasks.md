## 1. Storage backends
- [x] 1.1 Rewrite `homy-storage` on OpenDAL (fs, S3, WebDAV, SFTP) with timeout and retry layers
- [x] 1.2 SMB backend on `smb2`
- [x] 1.3 Conformance tests (put, get, range, stat, list, rename, delete, check) on folder,
      memory and, when configured, live S3, WebDAV, SFTP and SMB servers
- [x] 1.4 Docker compose `storage` profile and CI services

## 2. Server
- [x] 2.1 Migration `0025_storage.sql`
- [x] 2.2 Server key (`HOMY_SECRET_KEY` or generated) sealing credentials
- [x] 2.3 `Stores`, locations CRUD, connection test, routes, overview, moves
- [x] 2.4 Readable layout and `storage.place` / `storage.delete` jobs
- [x] 2.5 Relayout on rename, folder change, space change and after processing
- [x] 2.6 503 for unreachable storages; checks every 10 minutes
- [x] 2.7 Instance settings `external_storage` and `storage_private_networks`; `HOMY_STORAGE_ROOTS`
- [x] 2.8 Routes under `/storage` and integration tests

## 3. App
- [x] 3.1 Storage hooks and EN/FR strings in `@homy/core`
- [x] 3.2 Settings → Storage: storages, add/edit dialog, test connection, routes, moves
- [x] 3.3 Installation settings for connected storage

## 4. Tests and docs
- [x] 4.1 E2E: connect a folder, route photos, file on disk, lightbox, move off, remove
- [x] 4.2 E2E: an unreachable storage isn't saved; members don't see Storage
- [x] 4.3 Self-hosting docs
