## 1. Data and server
- [x] 1.1 Migration 0105: `space_id` and uniques on budgets, budget_months, budget_items; `created_by`
- [x] 1.2 `Viewer::view_space`, `Viewer::narrow`, `spaces::create` and `POST /api/spaces`
- [x] 1.3 Budget service and routes per space (`?space=`), edit role for writes
- [x] 1.4 Net worth and month review per space; forecast and alerts filter by space
- [x] 1.5 Assistant budget tool takes a `space`; money overview and chat review use the default space
- [x] 1.6 Portability: budget tables in `portable/tables.rs`
- [x] 1.7 `pnpm gen:api`

## 2. Client
- [x] 2.1 `useViewSpace`, `useCreateSpace`, `useCanEditSpace`; budget, insights and planning hooks take the space
- [x] 2.2 `SpaceSelect`, `CreateSpaceDialog`, `useSpaceFilter`; "New space" in Settings → Spaces
- [x] 2.3 `AppManifest.spaces` and `MONEY_SPACES`
- [x] 2.4 Money overview, Budget and net worth show one space; Accounts and Goals filter by space
- [x] 2.5 EN and FR strings

## 3. Tests
- [x] 3.1 Integration: named spaces, a budget per space, roles and visibility, net worth per space, portability
- [x] 3.2 e2e: create a space from the budget, plan in it, a member outside doesn't see it
