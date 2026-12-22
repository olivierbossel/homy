## Context

Files Homy writes to a storage live under its Homy folder (`root`, default `Homy`) at readable
paths, and move when their item changes. Existing libraries sit elsewhere on the same storage and
belong to the household, not to Homy.

## Goals / Non-Goals

**Goals:** index existing folders without copying; keep Homy in line with the folder over time;
never alter the household's files unless asked.
**Non-goals:** two-way sync of Homy edits (renames, folder moves) back to the storage; importing
into apps other than Photos and Documents; watching folders in real time.

## Decisions

- **Imported files are `files` rows that point at the file itself.** `storage_key` is the path
  from the storage's top with a leading `/`; `Stores::for_key` opens the storage at its top for
  those keys and in its Homy folder for the others. Every reader (`files::content`, thumbnails,
  indexing, the Files view, ZIPs) keeps working unchanged.
- **`import_id` marks them read-only.** The placement job returns early for them, so relayout,
  route changes, moving files off a storage and encryption never touch them; they are left out
  of the storage's own file count and of the root-change and removal checks.
- **Change detection by size and modification time**, as listed by the storage. No hashing during
  scans: a scan of a large library only lists. `sha256` holds a marker (`imported:size:mtime`);
  deduplication only ever looks at Homy-server rows.
- **Deletions.** A file deleted in Homy is recorded in `storage_import_skips` so rescans don't
  re-add it; with `delete_files` on, a delete job removes it from the storage. A file missing from
  the listing takes its item out of Homy, except when the whole listing is empty while the import
  had files, which looks like an unmounted share.
- **Documents keep their folder structure** as Homy folders (under one named after the imported
  folder), found or created per scan.
- **No automatic AI** for imported documents: a 5,000-file archive would otherwise spend the
  household's scan budget. PDF and text extraction and search still work.
- **Skipped names:** hidden files, `@…` and `#…` NAS folders, `Thumbs.db`, `desktop.ini`, files
  over 1 GiB, and anything inside the storage's Homy folder.

## Risks / Trade-offs

- A file renamed on the storage looks like a deletion plus an addition: its Homy item (albums,
  tags, notes) is recreated. Acceptable for a first version.
- Modification times from some backends are coarse; a change within the same second and size
  goes unnoticed until the next one.
