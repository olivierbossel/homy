## Why
Shared spaces made every item belong to Family, a member's own space or a shared space, but each
app showed several spaces its own way, and some views could not show them at all. A budget is the
plainest case: plans were the household's while spending counted the accounts each member sees, so
the same plan gave different numbers to different members. Members also could only get a shared
space by sharing an item with a set of people, so "Parents" could not exist before anything was in
it.

## What Changes
- Every app declares how it shows several spaces:
  - **merged**: independent items in one view, each with its badge. Filter tabs appear when the
    items are in more than one space.
  - **scoped**: totals of one space at a time, chosen with a space selector.
  - **none**: about people, not spaces.
- **BREAKING (data model)**: budgets, one-month amounts and planned costs belong to a space
  (migration 0105). Existing ones move to Family. Each space's budget counts only that space's
  accounts.
- Budget routes, net worth and the month review take `?space=` (`mine`, `family` or an id), which
  defaults to the member's default space. Forecast and alerts take it as an optional filter.
- `POST /api/spaces` creates a named shared space with chosen members and roles. "New space…" is
  available in the space selector and in Settings → Spaces.
- The assistant's budget tool takes a `space`.
- Budgets are exported and imported with their space.

## Impact
- Server:
  - migration `0105_space_budgets.sql`;
  - `homy-core`: `spaces.rs` (`Viewer::view_space`, `Viewer::narrow`, `create`), `apps/budget`,
    `apps/money/insights.rs`, `portable/tables.rs`;
  - routes: `budget`, `insights`, `planning`, `spaces`.
- Client:
  - `packages/core`: `spaces.ts` (`useViewSpace`, `useCreateSpace`, `useCanEditSpace`), and the
    budget, insights and planning hooks;
  - app: `SpaceSelect`, `CreateSpaceDialog` and `useSpaceFilter` in `components/spaces.tsx`,
    `AppManifest.spaces`, and the Money pages.
