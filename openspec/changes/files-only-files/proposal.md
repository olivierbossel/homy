## Why
Files lists Photos, Documents and the Inbox of each space next to the member's files. Those have their
own apps, so the same things show twice and the member's own files are one folder further down.

## What Changes
- The Files page shows the Files area only: a space opens directly on its files and folders.
- Counts, search, Favorites, Recents and "Download everything" cover the Files area only. Search no
  longer looks in the text of documents; the Documents app does.
- An old link to photos, documents or the Inbox in Files opens the files of that space.

## Impact
- Specs: `files`.
- Code: `homy-core/src/{files_view,files_find}.rs`, `routes/files.rs`,
  `packages/core/src/hooks/files.ts`, `apps/homy/src/routes/files/`, `settings-links.tsx`.
- No migration. The mounted drive (WebDAV) keeps every app's folders. Share links already made for
  albums and documents keep working and are managed in Settings.
