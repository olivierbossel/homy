## Why
Albums are a row of chips that scrolls sideways: past eight of them a member hunts for the right one, and the
row is gone once the page has scrolled. An open photo sits small in a large black panel, over its details.

## What Changes
- Albums are chosen from one button that opens a searchable list: covers, counts, sub-albums under their
  album. The page bar has it too.
- An open photo is the photo alone, as large as the window lets it be, with its actions on its top right
  corner and no close button: a click beside it, Esc or a swipe down closes it. A swipe left or right goes to another photo.
- Its details are in a drawer on the right, closed until asked for. The member's preference to always open
  it stays, and is off by default.

## Impact
- Specs: `photos`.
- Code: `album-picker.tsx` and `viewer.tsx` in `apps/homy/src/apps/photos/`, `findAlbums` in
  `packages/core/src/apps/photos.ts`, the default of `details` in the photo preferences.
