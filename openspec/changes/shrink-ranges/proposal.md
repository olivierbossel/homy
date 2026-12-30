# Shift + click moves the end of a range

## Why
A range could only grow. After picking twenty items with Shift + click, a Shift + click on the tenth changed nothing,
where file managers and photo apps drop the ten after it.

## What Changes
- While selecting, another Shift + click moves the end of the last range, back, further or to the other side of its start.
- What was picked before the range stays. Picking an item by itself ends the range: the next one starts there.

## Impact
- Specs: `app-shell`.
- Core: `selection.ts` remembers what the last range brought. No change in the server.
- App: Photos, Files and its Trash, the pages of the PDF editor.
