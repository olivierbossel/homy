## Why
Drawers stuck to the edge of the window look like another app beside the bars and panels, which all float. The
album button takes a row of its own under the toolbar.

## What Changes
- Every drawer floats, with space around it and four round corners. It is a design rule from now on.
- The album button is beside the title "Photos", level with the actions on the right. The title stays
  "Photos" in an album: the button beside it names the album.

## Impact
- Specs: `app-shell`, `photos`.
- Code: `components/ui/sheet.tsx` (a `size` instead of widths in each caller), every `SheetContent`,
  `PageHeader` (`beside`), Photos.
