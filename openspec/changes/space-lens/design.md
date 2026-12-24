## Storage
`space_views(household_id, user_id, hidden uuid[], focus uuid)`, one row per member and household,
no row meaning nothing hidden. It stores the **hidden** spaces, not the shown ones, so a space
created or joined later shows by default. `spaces::access` loads it with the member's spaces, so
every request (app, MCP token, chat channel) carries the lens without another round trip.

## Lists versus items
`Access::shown()` is the visible spaces minus the hidden ones, never empty (hiding everything
shows everything). `Viewer::bind()` keeps returning every visible space: opening, changing,
moving and counting an item use it, so a hidden item still opens from a link. List queries use
`Viewer::bind_list()`, and `Viewer::scope(All)` returns the shown spaces. An explicit filter
(`mine`, `family`, an id) is unchanged, and `narrow()` (a scoped view on one space) clears the lens.

## Focus
`Viewer::view_space(None)` reads the focus before the member's default space; `new_item_space()`
gives the focus space when the member may add to it. The client sends the focus as the `space` of
scoped views (`useViewSpace`), so a stale cache never shows another space's totals.

## Assistant
The system prompt says how many spaces the member hides, so the assistant can explain an empty
answer. It stays constant between lens changes, keeping the history cacheable.

## UI
The lens is a `DropdownMenu` (checkbox items, a Focus submenu of radio items), like the household
switcher above it: keyboard-reachable with no nested buttons. Scoped views show a `FocusChip` that
opens the same menu; merged lists show `HiddenSpacesNote` ("2 spaces hidden · Show all").
