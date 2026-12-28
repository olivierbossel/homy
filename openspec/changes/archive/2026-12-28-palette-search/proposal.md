## Why
The palette goes to pages, but finding one contact, bill or photo still means opening its app and searching there.

## What Changes
- Typing in the palette also finds items in every app that is on, and in Files: contacts, events, documents, photos,
  albums, people, bills, transactions, companies, subscriptions, shopping items, chores, folders and files.
- `@` looks in Contacts only, `#` in Photos, `>` in the commands, and Tab in the highlighted app.
- Before typing, the palette lists what the member opened lately and their favourite contacts and files.
- Events can be searched by title and place (`GET /api/events/search`).
- Searching contacts, documents, photos, bills, transactions and companies ignores accents, as Files does.

## Non-goals
- Acting on what is found, and adding in one line: the next change.

## Impact
- Specs: `app-shell`, `calendar`.
- Code: `packages/core/src/palette-search.ts`, `components/shell/palette/`, `calendar::search`, `files_find::fold_sql`, and
  the pages that now open an item from a link. No migration.
