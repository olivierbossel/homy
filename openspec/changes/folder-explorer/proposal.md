## Why
Settings ask for folders as typed text: the owner must know the exact path on the NAS by heart, and
a typo only shows later, when a scan fails.

## What Changes
- An explorer to pick a folder, opened by a Browse button next to the four folder fields: the
  folder to import, Homy's folder on a storage, a folder of the server, and the mail folder an
  address reads. Paths can still be typed.
- API routes that list folders one level at a time, for connected storages, for a storage's form
  before it is saved, for the server's allowed folders, and for a mail account.
- New folders can be made where Homy will write (Homy's folder, a server folder).

## Impact
- Specs: `storage`, `mailboxes`.
- Code: `homy-storage`, `homy-core/src/storage/browse.rs`, `homy-core/src/mailboxes/folders.rs`,
  `packages/core/src/hooks/folder-browser.ts`, `apps/homy/src/components/folder-picker.tsx`.
- No migration.
