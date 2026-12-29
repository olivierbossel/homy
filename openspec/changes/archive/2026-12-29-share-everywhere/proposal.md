# Share… offers the same ways, at the same place, in every app

## Why
"In Homy" was missing where members look for it first: their own calendar and address book (the
defaults, which could not leave their space), a single contact, a single event, the files of Files, and
the Share… of the Contacts and Calendar pages. And each menu had Share… somewhere else.

## What Changes
- A contact and an event can be shared alone: they go to the default address book or calendar of the
  people picked. The assistant and the API can do it too.
- A default calendar or address book can be shared. The space it leaves gets a new, empty default.
- A file or a folder of Files can be shared in Homy: it moves to the Files of the people picked.
- Share… of the Contacts and Calendar pages asks which list first, then who sees it.
- A member who can't change who sees an item is told who does.
- In every menu, sharing is one part of its own just above what deletes, and deleting is last.

## Impact
- Specs: spaces, contacts, calendar, files.
- Server: `spaces::share`, the default calendar and address book. No migration.
- App: `components/share/`, `components/item-menu.tsx` (the order of every menu).
