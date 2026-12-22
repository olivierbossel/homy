## Context

`files::store/content/release` were the only entry points for blobs; keys were
`households/{id}/{sha256}`, deduplicated per household.

## Decisions

- **OpenDAL + smb2.** OpenDAL covers fs, S3, WebDAV and SFTP (russh, pure Rust) behind one API.
  It has no SMB service; the `smb` crate conflicts with russh (pinned pre-release `pkcs1`), so
  SMB uses `smb2`, a pure-Rust client, behind the same `Storage` type. A timeout and retry layer
  keeps a dead NAS from hanging requests.
- **`Stores`** replaces `Storage` in the app state: the installation storage plus households'
  storages opened on demand and cached by `(id, updated_at)`.
- **Staged writes.** `files::put` still writes content-addressed to the Homy server
  (`location_id` NULL) and queues `storage.place` (5 s delay). The job reads the item that uses
  the file (photo, thumbnail/preview, document, inbox item), waits while it is still being
  processed (pending photo or document, for at most 10 minutes), computes the route and the
  readable path, copies, checks the size, switches the row, then deletes the old copy (on the
  server only when no other row uses the same bytes). A per-file advisory lock serialises jobs.
- **Paths are claimed** in `storage_paths(location_id, lower(path))` before writing, so two files
  never share a path even mid-move, and a path holding a file Homy didn't write is skipped
  (" (2)" and so on). Moving within one storage is a rename.
- **Relayout** after a rename, folder change, space change or processing only touches files
  already on a storage (or nudges a waiting placement); files still on the Homy server move only
  when the owner asks (`POST /storage/moves`, or routes with `move_existing`).
- **Thumbnails** follow their own route only; by default they stay on the server for speed.
- **Removal** of a storage is refused while files are on it; `empty` drops its routes and moves
  its files back. Deleting a household leaves files on its own storages.
- **Security.** Owner only; installation setting `external_storage` (off/admins/owners); folders
  need an installation admin and a path under `HOMY_STORAGE_ROOTS`; with
  `storage_private_networks` off, hosts resolving to private, loopback, link-local or CGNAT
  addresses are refused. Secrets are sealed with XChaCha20-Poly1305; SFTP keys are written 0600
  under `data_dir/keys`.

## Risks

- Losing the server key means re-entering storage credentials (documented).
- Folder renames re-place every document of the household; each job is cheap when nothing moves.
