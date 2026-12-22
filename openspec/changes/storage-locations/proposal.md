## Why

Every file of every household lives in one place: the server's disk or the installation's S3
bucket, under opaque content hashes. Households want their photos and papers on their own NAS or
cloud, in folders they can open without Homy, and to choose which data goes where.

## What Changes

- `homy-storage` moves to Apache OpenDAL (S3, WebDAV, SFTP, local folders) plus a pure-Rust SMB
  2/3 client (`smb2`), with range reads, stat, listing, rename and a connection check.
- A household owner connects storages (S3-compatible, WebDAV, SFTP, SMB; installation admins also
  folders under `HOMY_STORAGE_ROOTS`) and routes each kind of data (photos, documents, inbox,
  thumbnails, everything else) to one. Credentials are sealed with a server key
  (`HOMY_SECRET_KEY`, or one generated into the data dir) and never returned.
- Files are written to the Homy server first, then a `storage.place` job moves them to their
  storage under readable paths (`Photos/Family/2026/12/IMG_1234.jpg`), renames them when items
  are renamed or moved, never overwrites foreign files, and moves everything on request.
- Unreachable storages answer 503 for their files, are checked every 10 minutes, and uploads keep
  working meanwhile.
- Installation settings: who may connect storages, and whether private networks are allowed.
- Settings → Storage in the app; admin settings for the two new options.

## Capabilities

### New Capabilities
- `storage`: connected storages, routes, readable layout, moves and health.

### Modified Capabilities
- none (the instance settings gain two fields, described in the `storage` spec).

## Impact

- Migration `0025_storage.sql`; new env `HOMY_SECRET_KEY`, `HOMY_STORAGE_ROOTS`.
- Every module that stored files now takes `Stores` instead of `Storage`.
- Docker compose `storage` profile with S3/WebDAV/SFTP/Samba test servers, used by CI.
