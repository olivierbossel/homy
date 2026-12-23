## Why
Members look for an action on an item (delete a shopping item, compress a photo, call a contact)
and today have to open the item first, sometimes several levels deep. The owner asked for context
menus everywhere they make sense, by right click on desktop and long press on touch screens, so
any action is one gesture away. It is now a platform guideline (CLAUDE.md, openspec config).

## What Changes
- A shared `ItemMenu` (shadcn `context-menu`): right click or long press on an item opens its
  actions; `ItemMenuButton` offers the same actions behind a "…" button for keyboard and
  screen-reader users. A long press doesn't also open the item.
- Menus on: photos (open, download, make private / share, add to album, file into an album,
  compress, delete), albums (open, edit, new sub-album, delete), files and folders in Files
  (open, download, show in Photos, compress; download a folder as ZIP), shopping lists (open,
  rename, delete) and items (tick, edit, aisle, remove), contacts (open, edit, call, email,
  favourite, delete), chores (done, edit, remove) and Inbox items (open, retry or dismiss,
  delete).
- **Compress one photo or video** on demand, with the household's compression settings, even when
  the household stores originals (owner and admins): `POST /photos/{id}/compress`. Photos carry
  `compressed`.
- The Photos settings sheet uses the shared settings fields (`components/settings-fields.tsx`).
- The Money apps, Documents and Calendar get their menus in their own changes (other sessions own
  those pages).

## Capabilities
### New Capabilities
_None._

### Modified Capabilities
- `app-shell`: item context menus.
- `photos`: compress one photo on request.

## Impact
- App: `components/item-menu.tsx`; the Photos, Files, Shopping, Contacts, Chores and Inbox pages;
  EN and FR strings (`itemMenu`, a few in `shopping`, `contacts`).
- Server: `photos::compression::request` and `compress_with`, route `POST /photos/{id}/compress`,
  `Photo.compressed`.
- e2e: `context-menus.spec.ts` (right click, the "…" button, a long press on a phone).
