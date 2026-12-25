## App
- [x] Global focus outline (`--focus`, `.focus-inset`, menu items, input groups); per-component
      focus rings removed from shadcn components and app code
- [x] "Skip to content", `main` as focus target, focus moved after navigating to another module
- [x] `g` + letter shortcuts (`key` on every module), `?` shortcuts dialog, Files keeps its own
- [x] Shift+F10 / Menu key opens the focused item's context menu
- [x] Arrow keys in photos, documents, Inbox, contacts, shopping, bills and subscriptions
- [x] Hover-only buttons also show on focus; the shopping tick has a round outline
- [x] EN and FR strings

## Guidelines
- [x] `DESIGN.md` → Keyboard; `CLAUDE.md` rule for new features

## Tests
- [x] End-to-end tests `e2e/tests/keyboard.spec.ts`: skip link, outline on keyboard focus only,
      shortcuts and `?`, Shift+F10, arrow keys, a Tab walk of every module page
