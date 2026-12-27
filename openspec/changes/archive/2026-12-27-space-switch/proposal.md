## Why
Clicking a space in the selector adds it to the ones shown or takes it out. Going from one space to another, the
common case, takes several clicks.

## What Changes
- Picking a space (click, tap, Enter) switches to it: it is the only one selected, and the menu closes.
- With ⌘ (Ctrl on Windows and Linux) held, a click or Enter adds the space or takes it out, and the menu stays open.
  On touch screens a long press does.
- A line at the top of the menu says so, in the words of the device.

## Impact
- Specs: `app-shell`.
- Code: `components/spaces.tsx`, `lib/keys.ts`, `packages/core/src/spaces.ts` and its strings. No server change.
