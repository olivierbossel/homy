## 1. Data
- [x] 1.1 Migration 0120: `drive_folders`, `drive_files` (with `origin`, `deleted_at`)
- [x] 1.2 Storage placement for the Files area and the Trash; `files::release` keeps their files
- [x] 1.3 Backups include both tables

## 2. Server
- [x] 2.1 `files_view::index`: folders with what they stand for, empty ones, the Files area
- [x] 2.2 `files_ops`: mkdir, rename, transfer (conversion table), upload, delete, trash, restore,
  purge, empty, sweep, compress, extract
- [x] 2.3 Routes, OpenAPI, the 30-day sweep in the storage loop
- [x] 2.4 Integration tests (Files area, apps and Trash, read-only members)

## 3. Client
- [x] 3.1 Hooks (`useFilesOps`, `useFilesTrash`) and EN/FR strings
- [x] 3.2 Context menu actions, keys, clipboard, conflict and name dialogs, Undo toasts
- [x] 3.3 Uploads (files, folders, drops from the computer), drag and drop between panes and folders
- [x] 3.4 Trash view

## 4. Checks
- [x] 4.1 e2e: folders, upload, rename, copy/cut/paste, Undo, Trash; drag with a conflict;
  read-only member; long press on a phone
- [x] 4.2 Dev seed: a Files area
