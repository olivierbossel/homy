## Context
`ItemMenu` (components/item-menu.tsx) wraps a row; rows forward their props to their `<li>` so the
Radix trigger works.

## Decisions
- A row without any action for the member (yourself in Members) gets no menu (`disabled`), so the
  browser's own menu shows.
- "Keep only this one" reuses the "Keep the best" code with the chosen copy.
- Destructive actions go through the same confirmation as their button (forget a phone, remove a
  storage). Removing a member, dismissing a failure and deleting a duplicate stay one step, as their
  buttons already are.
- Copying a failure's error uses the clipboard API and a toast.
