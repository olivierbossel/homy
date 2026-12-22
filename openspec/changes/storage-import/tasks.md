## 1. Server

- [x] 1.1 Migration `0027_storage_import.sql`: imports, skips, `files.import_id`, `files.source_modified`
- [x] 1.2 `Stores::location_top` and `for_key`: keys starting with `/` are read and deleted from the storage's top
- [x] 1.3 Placement, relayout, moves and counts skip imported files; `files::release` records skips and deletes on the storage when asked
- [x] 1.4 `storage::import`: create (checks), update, rescan, delete, scan job (add, change, remove, empty-folder guard, document folders), hourly rescans
- [x] 1.5 No automatic AI reading for imported documents
- [x] 1.6 Routes and worker handler; unit and integration tests (photos and documents, rescans, skips, delete files, removal, permissions)

## 2. Client

- [x] 2.1 Import hooks in `packages/core`; regenerate the API client
- [x] 2.2 "Imported folders" in Settings → Storage: cards with status, counts, scan now, delete-files switch, remove; import dialog
- [x] 2.3 EN/FR strings; self-hosting docs

## 3. End to end

- [x] 3.1 Import a photo folder, see the photos, rescan after adding one, storage removal refused, remove the import and keep the files
