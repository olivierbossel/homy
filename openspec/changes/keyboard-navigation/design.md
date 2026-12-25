## Decisions
- **One unlayered `:focus-visible` rule** in `index.css` instead of per-component rings. Unlayered
  CSS wins over Tailwind's layered `outline-none`, so no component can hide focus by accident, and
  a new component is covered without doing anything. `.focus-inset` draws it inside for rows in
  clipped panels; menu items and options keep their highlight instead; an input group outlines the
  group. A base-layer radius gives square controls soft corners while focused (utilities win).
- **Solid Ember at 2px** rather than the old 60% ring: it reaches 3:1 against Paper and the dark
  Ground, as WCAG 2.2 focus appearance asks, and stays the one accent.
- **Shortcuts in the shell** (`components/shell/keyboard.tsx`), one window listener each. They stand
  down while typing, with a modifier, or while a dialog, menu or popover is open. A page with its
  own shortcuts marks its root `data-page-shortcuts` and keeps `?`.
- **The letter lives in the module's manifest** (`key` on `ModuleDef`, required), so a new app
  cannot forget it and the `?` list follows the apps that are on.
- **Focus after navigation only follows the member's own move** (a key or pointer press in the last
  2 s) and only when focus was in the navigation or nowhere, so redirects, the first load and moves
  inside a module (a folder, a tab) leave focus alone.
- **Keyboard context menu by a synthetic `contextmenu` event** at the focused element: every Radix
  `ContextMenu` already listens for it, so each item menu works without changes.
- **Arrow navigation by markers and geometry**: `data-arrow-nav` + `data-arrow-item` for grids
  (↑/↓ pick the nearest item in the next row on screen, so any column count works) and
  `data-arrow-nav="rows"` for lists (each `li`'s first control). No React state, so lists need
  only an attribute.
