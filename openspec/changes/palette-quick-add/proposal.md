## Why
Buying milk or noting the dentist takes a form, and paying a bill found in the palette takes opening it.

## What Changes
- "add milk" puts it on the shopping list and "dentist Tuesday 14:00" makes an event, in English and French. The palette says
  what Enter will add, then offers Undo and Open.
- ⌘Enter, a right click or a long press on a found item lists what can be done to it: call, email or copy a contact; mark a
  bill paid or open again; tick a shopping item or a chore; download or share a photo, a document or a file.

## Non-goals
- Deleting from the palette, and understanding free text: Ask Homy does that.

## Impact
- Specs: `app-shell`.
- Code: `packages/core/src/quick-add.ts`, `components/shell/palette/`. No server change.
