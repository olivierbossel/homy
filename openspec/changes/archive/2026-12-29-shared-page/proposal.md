# A page of everything a member shares

## Why
A member shares by link and in Homy, but could see only half of it: Settings → Shared links listed
links, where they could be stopped and not changed, and where stopped ones stayed for ever. Links to
calendars and address books could not be changed at all. Nothing told a member what of theirs the
others see.

## What Changes
- A page, **Shared**, opened from the account menu, the palette, `g l` and the Share window. It replaces
  Settings → Shared links.
- **By link**: links of every kind in one list, each to copy, change, stop, send or show. Those that are
  over are behind a filter, and can be deleted for good.
- **In Homy**: what the member added and others see, by kind and by space, each to open, share with
  others or take back.
- Links to calendars and address books can be changed, like the others, and keep their address.

## Impact
- Specs: spaces, files, calendar, contacts, app-shell.
- Server: `shared_items.rs` and `GET /spaces/shared`, `PATCH /calendar-shares/{id}` and
  `/contact-shares/{id}`, `DELETE …?forever=true` for the three kinds of links. No migration.
- App: `routes/shared/`, `components/share/` (`sources.tsx`, `kinds.tsx`, one row for every link).
