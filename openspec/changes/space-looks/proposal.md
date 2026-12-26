## Why
Every item is in a space, but apps barely showed which. In Photos, everything outside Family had the
same grey lock, so a member's own photo and one shared with two people looked alike, and the
full-screen view called shared photos "Private". Contacts, the Inbox and Files showed no space at
all, and nothing said where an upload would go before it went there.

## What Changes
- Each space has a color and an icon, the same for everyone who sees it. New and existing spaces get
  one; the editors of a shared space, each member for their own and the owner and admins for Family
  change it in Settings → Spaces, or when they create a space.
- One space mark in every app, Family included: a small badge in the space's color with its icon,
  and the name when that says more. Its accessible name gives the space and who sees it.
- The mark opens a card: who sees the space, "Show only this space" and "Move or share…". Where the
  mark is inside a button, the item's menu opens the card.
- "Adding to ● Parents · who sees it" in every create form, and beside Upload in Photos and
  Documents, where it also picks another space.
- Fixed: the full-screen photo view no longer calls shared photos private, and offers every space.

## Impact
- Server: migration `0150_space_looks.sql`; `homy-core`: `palette.rs` (colors shared with calendars
  and address books), `spaces.rs` (`update`), `files_view.rs` (`space_id` of folders), `portable/`;
  `PATCH` and `POST /api/spaces`.
- Client: `packages/core` `colors.ts` and `spaces.ts`; app: `components/space-look.tsx`,
  `components/spaces.tsx` (`SpaceMark`, `AddingTo`), `components/color-picker.tsx`, Settings →
  Spaces and the pages of every app.
