## Context

Files is built from the database (`files_view`), never by listing a storage. Phase 1 made it a
read-only file manager. Photos and Documents already have their own services (albums, folders,
spaces and approvals); stored bytes are content-addressed per household (`files::store`).

## Goals / Non-Goals

- Goals: change anything a member may change from Files, with Undo; a home for any file.
- Non-goals: version history, sharing links, search (later changes); long-running operations as
  jobs (everything runs in the request for now).

## Decisions

- **Two tables, not a generic one.** `drive_folders` and `drive_files` hold the Files area.
  Photos and documents keep their tables; Files converts between them through their services, so
  their rules (approvals, indexing, thumbnails) still apply.
- **The index.** `files_view::index` returns every file and every folder with what it stands for
  (`Place`: space, app, album, date, Documents folder, Files folder). Operations resolve paths
  through it, so a path the member can't see is a 404, and the tree shows empty folders.
- **Copies re-store the bytes.** `files::store` keeps one blob per household; each copy gets its
  own `files` row, because a row has one place on a storage.
- **Moving into the Files area keeps the stored file.** A photo, document or Inbox item moved there
  (or deleted) hands its `files` row to a `drive_files` row, so nothing is read or copied.
- **The Trash is the Files area.** Trashed items are `drive_*` rows with `deleted_at`; a photo or
  document deleted from Files becomes one, with `origin` saying what it was. A deleted album or
  Documents folder becomes a trashed Files folder holding its files. Restore recreates them;
  photos come back from the same stored file. Storages keep trashed files under `.homy/trash`.
- **Conflicts** are checked against the index before anything is done: with `ask`, the clashing
  names come back and nothing changes, so a batch never half-applies on a clash.
- **Undo** is client-side: each answer lists `{from, to, trash_ids}`, and the page sends the
  inverse operation.
- **Refusals.** Albums and months stay in Photos (copy them instead); spaces and app folders
  can't be moved, renamed or deleted; the Inbox only receives; photos and Inbox files keep their
  names; Inbox files are dismissed from the Inbox, not deleted from Files.

## Risks / Trade-offs

- Large copies and ZIPs are read into memory (ZIPs capped at 2 GB). A job queue can come later.
- Folder moves between apps run item by item; a failure midway leaves what was done done (the
  answer and Undo still describe it).
