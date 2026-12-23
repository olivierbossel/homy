## Why
A member's data lives in one installation and one household. When a child moves out and starts a
family, or a family moves to another server, there is no way to take their documents, photos,
calendars, contacts, lists and money records with them. Spaces (shared-spaces) now say exactly
what belongs to whom, so a member can export what is theirs and import it elsewhere.

## What Changes
- Settings → You → Your data: **Export my data** builds a `.homy` archive in the background: a
  manifest, one NDJSON file per table and the files, deduplicated by SHA-256. By default it holds the
  member's own space and what they added to Family and shared spaces; optionally everything they can
  see. Secrets (mail passwords, calendar and bank connections, tokens, channel links, AI keys) and
  other members' private items never leave.
- **Import data**: upload a `.homy` archive (chunked, resumable). A background job gives every item a
  new id, keeps references between items, dedupes files, and puts everything in the importer's own
  space or, for the household owner and admins, in Family. Shared spaces of the archive become shared
  spaces of the importer, ready to share. Data of apps that are off is imported and stays hidden. A
  summary says what was imported per kind and what was skipped and why.
- The owner can export what a former member left (Members → Left by former members) to hand it to
  them, before deleting it.
- Migration 0101: `data_exports` and `data_imports`.

## Impact
- New capability `portability`. Server: `homy-core/src/portable/` (format, table registry,
  export, import), routes in `homy-api/src/routes/portability.rs`, two job kinds. Client:
  `packages/core/src/portability.ts`, Settings → You → Your data.
- Archives are written under the data dir (`exports/`) and expire after 7 days.
