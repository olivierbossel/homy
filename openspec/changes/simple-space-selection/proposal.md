## Why
The sidebar shows a household switcher to people with a single household. Below it, the space selector says
"All spaces" or "2 spaces" without naming them, and also holds a "focus" space that silently decides which
budget shows and where new items go. Members don't understand what they are looking at.

## What Changes
- One idea: a member selects spaces, every app shows what is in them, and a dot in the space's color says
  which space each item is in, Mine included.
- The closed selector names the selected spaces. Mine and Family are selected by default. A space someone
  adds the member to stays unselected until they select it; one they create is selected at once.
- The focus space is removed. Money adds up the selected spaces, and a new item goes to the space chosen in
  preferences, else Mine.
- The household switcher only shows with two households or more. Creating and joining a household move to
  the user menu.
- Everyone's saved choice is reset to the new default.

## Impact
- Specs: `spaces`, `app-shell`, `households`, `instance`, `budget`, `money`, `photos`.
- Code: `homy-core/src/spaces.rs`, `apps/budget`, `apps/money`, their routes and assistant tools,
  `packages/core/src/spaces.ts`, the shell, the space mark, the Money pages.
- API: `/me/space-view` holds `selected` instead of `hidden` and `focus`; budgets carry `space_ids` and each
  line its `parts`.
- Migration 0174 empties `space_views` and changes its columns.
