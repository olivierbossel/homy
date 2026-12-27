## Why
The filters of Photos took a third of the screen before the first photo. "Adding to…" sat among them, far
from the button it belongs to, and the colored disc of a space on every photo fought with the pictures.

## What Changes
- Photos has a slim toolbar: views, search, slideshow and selection on one row, albums on another that
  scrolls sideways.
- "Add photos" and Documents' "Upload" open a window to choose, drop or paste files and pick their space.
  Files dropped or pasted on the page open it too. It replaces "Adding to…".
- A photo shows its space only when it isn't Mine, by a small white icon.
- The scanner has its own space choice.

## Impact
- Specs: `spaces`, `photos`, `documents`.
- Code: `apps/homy/src/components/add-files-dialog.tsx`, `space-look.tsx`, `spaces.tsx`,
  `apps/photos/page.tsx`, `apps/documents/`.
