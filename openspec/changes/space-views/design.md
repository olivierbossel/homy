## Context
After shared-spaces, every item table has `space_id`, and `Viewer` gives the visible spaces. The
SQL of every Money total already filters accounts with `Viewer::sql`/`Viewer::bind`.

## Decisions

### Three display modes
- **merged**: Calendar, Documents, Photos, Contacts, Shopping, and the Money lists (accounts, bills,
  recurring, goals, companies). Items show `PrivateMark`. `useSpaceFilter(items)` shows
  `SpaceFilterTabs` only when the items are in more than one space.
  - Contacts filter by address book, which carries the space.
  - Bills and recurring keep their server totals over every visible space, so they show badges
    without a filter.
- **scoped**: the Money overview, Budget, net worth and the month review. `SpaceSelect` picks the
  space. One choice per household is shared by every scoped view (`useViewSpace`, a zustand store
  in `packages/core`), so the Money pages stay together. It falls back to the member's default
  space, and to that default when the picked shared space is gone.
- **none**: Chores, shared expenses and taxes.
- `AppManifest.spaces` is required: `SpaceMode`, or a map per section (`MONEY_SPACES`).

### Narrowed viewer
- `Viewer::narrow(space)` returns the same member seeing only `space`, with their role in it.
  Every query built on `Viewer::sql` then counts that space alone, with no SQL changes in the
  forecast, alerts, review or net worth.
- `Viewer::view_space(Option<Space>)` resolves a requested space for reading: Family, the member's
  own space, or an id they see (404 otherwise). It defaults to the member's default space.

### Budgets per space (0105)
- `budgets`, `budget_months` and `budget_items` get `space_id NOT NULL REFERENCES spaces ON DELETE
  CASCADE`, backfilled to Family.
- The uniques become `(space_id, category_id)` and `(space_id, category_id, month)`.
- `created_by` is added to `budgets` and `budget_months` for portability.
- A shared space can only be deleted when it holds no items (its accounts included), so its plans
  have nothing left to count and go with it.
- Categories and rules stay household-wide.
- Writes need the `edit` role (403 for readers). Planned costs by id are found among the visible
  spaces (404 otherwise).

### Merged vs scoped money endpoints
- Forecast and alerts list things per account. With `?space=` they narrow; without it they cover
  every visible space.
- On the Money overview, balances, the forecast, the budget and the review follow the picked space.
  Alerts stay on every space, as on Today: they are things to act on, and a member should not miss
  one about their own account because the overview shows Family.
- Net worth and the review are totals: they always read one space.
- The monthly chat review uses the member's default space.

### Named spaces
`POST /api/spaces { name, members: [{user_id, role}] }`:
- the caller is always in, with `edit`;
- at least one other member is needed;
- members must be in the household; names have 1–80 characters.

Several spaces may have the same people. `POST /api/spaces/for` keeps returning the oldest one with
exactly that set (personal when alone, Family when everyone), so "Share…" behaves as before.

## Risks
- Members who relied on one budget mixing their own and Family accounts now see two budgets. This
  is intended: a budget's numbers are now the same for everyone who sees it.
