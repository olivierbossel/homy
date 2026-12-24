## Why

Files shows Photos, Documents and the Inbox as folders, but a member can't change anything there,
and files that are neither a photo nor a document (a spreadsheet, a ZIP, plans) have no home.
Members want a file manager: new folders, rename, copy, cut and paste, drag and drop, uploads of
files and whole folders, a Trash with Undo, and ZIP files.

## What Changes

- A Files area in every space: `<space>/Files/…` holds plain folders and files of any type. On a
  connected storage it is laid out the same way.
- Operations on any Files path, doing what the target folder stands for: a file put in an album
  becomes a photo, in Documents a document, in the Files area a plain file. Within an app, moves
  are the app's own (a document changes folder, a photo its album). A copy is an independent item
  sharing the stored bytes; a photo copied into an album is added to it.
- New folders (Files folder, Documents folder or album), renames (Files files, documents, folders,
  albums; photos and Inbox files keep their names), moves and copies with name clashes asked
  about once (keep both, replace, skip), uploads with their folders, ZIP files made and unpacked
  in the Files area.
- A Trash: deleting from Files puts things there; photos, documents, albums and Documents folders
  remember what they were, so Restore brings them back where they were. Purge, Empty, and a sweep
  after 30 days.
- The page: cut/copy/paste (keys and menus), F2, Delete, Cmd/Ctrl-Shift-N, Cmd/Ctrl-Z, drag and
  drop between panes and onto folders (Alt copies), files dropped from the computer, an Upload
  menu, a conflict dialog, Undo toasts and a Trash view.
- Members change only spaces they edit; a member whose uploads need approval can't put Files
  items in another space.
- API: `POST /files/folders`, `/files/rename`, `/files/transfer`, `/files/delete`,
  `/files/upload`, `/files/compress`, `/files/extract`, `GET|DELETE /files/trash`,
  `POST /files/trash/restore`, `/files/trash/purge`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `files`: the Files area, changes made through Files, the Trash.

## Impact

- Migration 0120 (`drive_folders`, `drive_files`); placement on storages; backups include them.
- `homy-core`: `files_view` builds an index of every folder (empty ones too), `files_ops`.
- The Files page in `apps/homy`, hooks and strings in `packages/core`, dev seed.
