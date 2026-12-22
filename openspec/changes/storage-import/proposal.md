## Why

Households connecting a NAS usually have years of photos and scans on it already. Copying them
into Homy would double the space and fork the library; they want Homy to see those files where
they are.

## What Changes

- An owner imports a folder of a connected storage into Photos or Documents, in the Family space
  or a member's. Files are indexed in place (no copy) and go through the usual photo and document
  pipelines.
- Imports are scanned hourly and on demand: new files are added, changed files (size or
  modification time) processed again, missing files removed. An import whose folder suddenly
  lists empty keeps its items.
- Imported files are never moved, renamed or encrypted by Homy. Deleting one in Homy hides it
  (a rescan won't bring it back) unless the import is set to delete files on the storage too.
- Removing an import takes its items out of Homy and leaves the files. A storage with imports
  can't be removed.
- Imported documents are not read by the AI on their own.

## Capabilities

### New Capabilities
- none

### Modified Capabilities
- `storage`: importing existing folders by reference.

## Impact

- Migration `0027_storage_import.sql` (`storage_imports`, `storage_import_skips`,
  `files.import_id`, `files.source_modified`).
- `homy-core/src/storage/import.rs`; placement, release and deletion learn about imported files;
  `Stores::location_top` / `for_key` open a storage from its top for keys starting with `/`.
- API: `GET /storage/imports`, `POST /storage/locations/{id}/imports`,
  `PATCH/DELETE /storage/imports/{id}`, `POST /storage/imports/{id}/scan`; job `storage.import_scan`.
- Client: import hooks, "Imported folders" in Settings → Storage, EN/FR strings; docs.
