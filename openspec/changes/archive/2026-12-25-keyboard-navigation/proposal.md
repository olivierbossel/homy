## Why
Homy should work with the keyboard alone, simply and cleanly. Focus styles today differ from one
control to the next (a faint 3px ring, a 2px outline, a background, or nothing), and there is no
way to skip the sidebar, jump between modules, open an item's actions or move through a long list
without pressing Tab many times.

## What Changes
- One keyboard focus outline everywhere: 2px solid Ember, 2px outside the element, following its
  corners, shown only for keyboard focus. It is a single global rule; components drop their own
  focus rings.
- "Skip to content" is the first Tab stop; opening another module moves focus to its page.
- `g` then a letter opens a module (each module declares its letter), Settings or Household
  settings. `?` lists every shortcut (Files keeps its own list).
- Shift+F10 or the Menu key opens the context menu of what has focus.
- Arrow keys, Home and End move through long collections: photos, documents, the Inbox, contacts,
  shopping items, bills and subscriptions.
- Controls that showed only on hover also show on focus.
- A keyboard guideline in `DESIGN.md` (→ Keyboard) and `CLAUDE.md`, for every future feature.

## Non-goals
- Shortcuts that change data (beyond what Files already has).
- Roving focus (a single Tab stop per collection): Tab still visits every control.

## Impact
- Specs: `app-shell`. App only (`apps/homy`); no server, API or core logic change; EN and FR strings.
