## Decisions
- **One palette, from what exists.** Commands come from the app manifests, the settings sections, the space selector and
  the page's `PageHeader`, so a new app, section or page action is in it without code of its own.
- **Page actions are published by `PageHeader`**, read when the palette renders. Left out: what is disabled, what
  deletes. Submenus are opened out.
- **Adding goes through the page.** A command opens `?open=new` (or `upload`, `scan`, `new-album`) and the page opens
  its own form, so there is one form per thing.
- **What is picked runs after the palette closed** and gave focus back, so the window it opens keeps its focus.
- **Our own ranking** (`rankItems`), not cmdk's fuzzy one: every word must match, and habits only settle near ties.
