## Server
- [x] Migration 0130: `space_views`
- [x] `Access.hidden` / `focus`, `Access::shown()`, `Viewer::bind_list()`, `scope(All)` on the lens
- [x] List queries on `bind_list()` (inbox, shopping, accounts, transactions, bills, subscriptions, contacts, albums, goals, folders)
- [x] `view_space` and `new_item_space` read the focus (documents, accounts)
- [x] `GET` / `PUT /api/spaces/view`, assistant prompt line, `pnpm gen:api`

## App
- [x] Core: `useSpaceView`, `useSetSpaceView`, `useSpaceLens` (`lensOf`), `useViewSpace` and `useDefaultSpace` on the focus
- [x] `SpaceLens` under the household switcher (sidebar and More sheet), `FocusChip`, `HiddenSpacesNote`
- [x] Remove per-app space tabs (Calendar, Documents, Photos, accounts, goals), the budget's select and Photos' "Open on"
- [x] EN and FR strings

## Tests
- [x] Server integration tests `tests/it/space_view.rs`; unit tests of `Access::shown` and `lensOf`
- [x] End-to-end tests in `e2e/tests/space-views.spec.ts` (hide a space across apps, focus, new items, child, phone), updated budget, calendar and photo preferences specs
