## Context
shadcn's `context-menu` (Radix) opens on right click and, on touch screens, on a 700 ms long press.
Pages already had some actions in `DropdownMenu`s or dialogs.

## Decisions
- **One list of actions, two menus.** Callers build `ItemActions` (label, icon, onSelect,
  destructive, separated, submenu items; falsy entries dropped) and pass it to `ItemMenu` (the
  context menu) and, where an action has no other button, to `ItemMenuButton` (a "…" dropdown), so
  both always match.
- **Trigger on the item element.** `ItemMenu` uses the trigger `asChild`, so it wraps the existing
  `li`/row and adds no element. Rows that are components forward the trigger props to their `li`.
  `-webkit-touch-callout: none` stops iOS's image callout on a long press.
- **A long press is not a tap.** Radix doesn't cancel the click that ends a long press; `ItemMenu`
  swallows a click on the item within a second of its menu opening.
- **Destructive actions** keep the confirmation they have elsewhere (photos, contacts); quick
  ones (a shopping item, an Inbox item, a chore) act at once with a toast, as their buttons do.
- **Unmounting rows.** Actions that remove their row await `mutateAsync` before the toast,
  because `mutate` callbacks are dropped when the row unmounts.
- **Compress one.** A `photo.compress` job with `force: true` uses the household's settings even
  when it stores originals. The route answers 409 when the photo is compressed already (or was
  tried and kept) or still processing, 404 outside the household, 403 for members.

## Risks / Trade-offs
- Right click no longer shows the browser's own menu on these items (copy image…) → Download is
  in the menu.
