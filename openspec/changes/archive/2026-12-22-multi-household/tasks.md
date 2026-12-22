## 1. Server
- [x] 1.1 Migration `0023_multi_household.sql` (`last_used_at`, unique Telegram token)
- [x] 1.2 `auth`: default household by last use, `session_user`, 403 for a token with another household
- [x] 1.3 `SignedIn` extractor; `/me` with optional household fields and `can_create_households`
- [x] 1.4 `households`: create with currency, `use_household`, `delete`, `delete_current`; invite 409
- [x] 1.5 `members::detach` for leaving and removal; files released after commit
- [x] 1.6 Routes `GET /households`, `POST /households/{id}/use`, `POST /households/current/leave`, `DELETE /households/current`
- [x] 1.7 Refuse a Telegram bot already connected to another household
- [x] 1.8 Integration tests (`tests/households_multi.rs`)

## 2. App
- [x] 2.1 Core hooks: create, join, leave, delete, switch with `/use`, household sync
- [x] 2.2 Switcher: roles, "New household…", "Join with a code…"
- [x] 2.3 Settings → Household danger zone (leave, delete with type-to-confirm)
- [x] 2.4 No-household screen; access-ended offers other households
- [x] 2.5 EN/FR strings

## 3. Tests
- [x] 3.1 E2E (`e2e/tests/households.spec.ts`): create and switch, join and leave, delete, stale household, phone
