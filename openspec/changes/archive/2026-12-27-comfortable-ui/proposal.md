# Comfortable for everyone

## Why
The app felt tight, most of all in Files, the sidebar and menus: 32px buttons, 28px menu rows, 14px
text and 12px hints. That is hard to read and to tap for a child of 8 or an adult who isn't at ease
with technology. Page headers also showed every action at once, so the main one didn't stand out.

## What Changes
- Everything has more room: controls are at least 40px with a mouse and 44px on touch screens, text
  is 16px and hints 14px, and panels, menus, windows and side sheets have more padding.
- A page's header shows its main action in words. Import, export, sync, settings and other rarer
  actions move into one "Options" (…) menu. No action is removed.
- In Files one click opens a folder or a file. Cmd/Ctrl-click, Shift-click, Select mode and the
  keyboard still select. The details panel is closed until asked for.
- The phone's dock has a word under each icon.
- The profile menu starts with who is signed in.

## Impact
- Specs: `app-shell`, `files`, `mobile`.
- Code: `apps/homy/src/index.css`, `components/ui`, `components/shell`, `components/item-menu.tsx`,
  every page; `packages/core/src/i18n`; `PRODUCT.md`, `DESIGN.md`, `CLAUDE.md`.
- No API or data change, no new setting, no new colour.
