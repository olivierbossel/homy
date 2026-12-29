# Selecting several items: the same gestures everywhere

## Why
Photos could only be picked one by one, after pressing Select. In Files, Cmd + click picked items without starting
Select mode, where Shift did nothing. The Trash and the pages of a PDF had no ranges.

## What Changes
- Cmd/Ctrl + click on an item starts selecting with it, wherever several items can be picked.
- While selecting, Shift + click adds everything from the last one picked, in both directions. Earlier picks stay.
- Esc stops selecting. The gestures work with Enter and Space too.
- In Files, a click after Cmd + click ticks an item instead of opening it, until Done or Esc.

## Impact
- Specs: `app-shell`, `files`.
- Core: `selection.ts`; a photo range reads the photos that aren't loaded yet. No change in the server.
- App: `lib/selecting.ts`, Photos, Files and its Trash, the pages of the PDF editor.
