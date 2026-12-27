## Why
Spaces, calendars and address books all use color, so a color never says which of them it means. And the member's
own items, the normal case, carry a mark that says nothing useful.

## What Changes
- Spaces have no color. Color belongs to calendars and address books.
- An item of another space has the space's icon, gray, after its title, in every app, events and contacts included.
- The member's own items and their space have no mark at all.
- Icons tell spaces apart: a new space gets one few others have, and spaces on an old default get one too.

## Impact
- Specs: `spaces`, `calendar`, `contacts`, `app-shell`.
- Code: `spaces.rs`, `palette.rs`, `portable/`, `components/spaces.tsx`, `components/space-look.tsx`, all apps.
- **BREAKING** API: `color` is gone from spaces; one that is sent is ignored.
- Migration 0176 changes default icons and drops `spaces.color`: chosen space colors are lost.
