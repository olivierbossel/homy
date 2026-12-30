# Several at once on the Shared page

## Why
The Shared page lists everything a member shares, one row at a time. Stopping old links or taking back a dozen items
means as many clicks.

## What Changes
- Rows can be picked, with the same gestures as in Photos and the Trash, and "Select all" takes the whole list.
- By link: copy, stop, delete for good; managers approve or refuse children's links. Stopping and deleting several asks first.
- In Homy: change who sees them, or Only me, with one Undo.
- One that fails doesn't stop the others, and stays picked.

## Impact
- Specs: `spaces`.
- App: the Shared page, the picker of who sees an item (now for several), a floating bar shared with Photos.
- No change in the server: each action is the one of a single row.
