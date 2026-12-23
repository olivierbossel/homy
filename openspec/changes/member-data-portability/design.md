## Context
After shared-spaces every item table has `space_id` and `created_by`, children follow their parent
(list items, transactions, events of a calendar, contacts of a book, photos of an album). Files are
blobs behind `files` rows, stored through `Stores`. Long work runs as `homy_jobs` jobs; large
uploads go through `uploads` (chunked, SHA-256 checked).

## Decisions

### One generic table registry, not per-app code
`portable::tables` lists every exported table once: its app, how rows are chosen (by space, by
parent, by user), its references to other exported tables, its file columns, its user columns and
the columns dropped on the way (sync state, embeddings, generated search columns). Export and import
both walk this list in dependency order. A new table is one entry. Rejected: a `Portable` trait per
app, which repeats the same select/remap code in a dozen places.

### Archive format v1
A zip: `manifest.json` (`format: 1`, exporter's name and email, source household name, exported_at,
scope, spaces of the archive with kind and name, counts per table), `data/<table>.ndjson` (rows as
JSON, as the database returns them minus `household_id`), `files/<sha256>` (each blob once). Rows
keep their original ids; the importer remaps them. Reading tolerates columns it doesn't know
(dropped) and missing ones (database defaults), so archives move between versions.

### What is exported
- Scope `mine` (default): rows in the member's personal space and rows they created in the Family and
  shared spaces they see. Scope `everything`: every row they see.
- Children follow their exported parents. Events and contacts also come along when the member
  created them, with their calendar or book.
- Files referenced by exported documents and photos (thumbnails and previews too, outside the
  quota); the member's assistant conversations. Preferences stay with the installation.
- Categories referenced by transactions, budgets and subscriptions travel by kind and name and are
  matched or created on import. Merchants are not exported: they are rebuilt.
- Never: mailboxes, calendar and storage accounts, bank connections, tokens, channel links, AI
  providers, other members' private rows, jobs, derived data (chunks, embeddings, faces). Synced
  calendars and books are exported as local ones.

### Import
- One job reads the archive from disk (never whole in memory), checks the manifest, and checks the
  importer's storage quota against the files' total size before writing anything.
- Every id gets a new UUID through one map, so references stay correct; references to rows that are
  not in the archive become NULL.
- Space: personal and Family rows of the archive go to the target the importer picked (own space, or
  Family for owners and admins); each shared space of the archive becomes a new shared space holding
  only the importer, with the same name.
- `created_by` and user columns become the importer. Defaults (`is_default`) are cleared so the
  target's own default calendar and book stay.
- Insert uses only columns the archive and the table both have:
  `INSERT INTO t (cols) SELECT cols FROM jsonb_populate_record(NULL::t, $1)`.
- Files are stored again with `files::store` into the row's new space (encryption and placement
  follow), deduplicated by SHA-256 within the import.
- After insert, documents and photos are queued for indexing and analysis.
- The import runs in one transaction for rows, with a savepoint per row: a row the database refuses
  is left out and counted in the summary, the rest goes in. Stored files of a failed import are
  released.

### Jobs and tables (migration 0101)
`data_exports(id, household_id, user_id, scope, space_id NULL (former member), status, size_bytes,
counts, error, created_at, finished_at, expires_at, download_key)` and `data_imports(id,
household_id, user_id, target, filename, status, summary, error, created_at, finished_at)`. Archives
live in `<data>/exports/<id>.homy` for 7 days; expired ones are deleted whenever the household's
exports are listed or a new one is asked for (no extra timer).

### Download and upload
- The download is a plain link carrying the export's random `download_key`
  (`GET /portability/exports/{id}/download?key=…`), so a browser or the desktop app saves the archive
  as it streams, without holding gigabytes in memory or needing the bearer token. Only the member who
  asked for the export lists it and so learns the key; a wrong key answers 404.
- The import goes through the resumable uploads (chunks, SHA-256). A `.homy` upload may be up to
  `HOMY_MAX_IMPORT_MB` (20 GB by default) instead of `HOMY_MAX_UPLOAD_MB`; the quota check of the
  import job bounds what it brings in.

### Who created what
Scope `mine` relies on `created_by`. Creating shopping lists, folders and contacts now records it
(it was missing there); rows made before have no creator and travel only from the personal space.

## Risks
- Large archives: export streams entries to disk; import reads entries one by one.
- Schema drift between versions: handled by column intersection and NULLing unknown references; the
  format number gates incompatible changes.
