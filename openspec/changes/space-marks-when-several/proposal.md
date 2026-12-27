## Why
With one space selected, every item is in it: the same icon on each of them says nothing.

## What Changes
- Apps show the icons of spaces only while several are selected. Items of Mine still never have one.
- The sidebar's selector, the choice of a space in forms, and Settings keep their icons: they name spaces.

## Impact
- Specs: `spaces`, `calendar`, `contacts`.
- Code: `useIsMarked` in `packages/core/src/spaces.ts`, `components/spaces.tsx`, Calendar, Photos, Files.
