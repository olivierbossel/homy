## 1. Server
- [x] 1.1 Migration `0020_chores.sql`: chores, completions, pocket entries, allowances
- [x] 1.2 Chores service: board, create/update/archive, tick/undo, approve/reject with reward
- [x] 1.3 Pocket service: visible pockets, entries, allowance catch-up, set/stop allowance
- [x] 1.4 Routes under `/chores` and `/pocket`, gated by `AppId::Chores`; assistant `chores` tool
- [x] 1.5 Unit tests (periods, paydays) and integration tests (`tests/chores.rs`)

## 2. App
- [x] 2.1 Core hooks and EN/FR strings
- [x] 2.2 Chores page: chores by period, ticks, approvals, new/edit dialog
- [x] 2.3 Pocket money tab: balances, allowance, add money, "I spent", history
- [x] 2.4 Today pill and app registry entry

## 3. Tests
- [x] 3.1 E2E (`e2e/tests/chores.spec.ts`): chore → child tick → approval → reward; allowance and
  spending; other adults and turning the app off
