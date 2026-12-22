## 1. Data
- [x] 1.1 Migration `0016_members.sql`: member policy columns, household quotas, user preferences, `ai_usage`

## 2. Server
- [x] 2.1 `homy-ai`: `Usage` returned by `chat` and `extract` (Claude, Ollama)
- [x] 2.2 `members.rs`: policy get/update (owner), child defaults, preferences, usage
- [x] 2.3 `AuthContext`: effective apps and policy
- [x] 2.4 `ai.rs`: `check`/`record` usage; metering in assistant, inbox, documents, categorize
- [x] 2.5 `WRITES` per app; read-only tool filtering; child prompt addendum
- [x] 2.6 Channels: refuse links and messages when channels are off; per-member apps and rights
- [x] 2.7 Endpoints: member policy, `/me/usage`, `/me/preferences`, `/me` fields, household quotas
- [x] 2.8 Tests `tests/members.rs`

## 3. Client
- [x] 3.1 `packages/core`: effective apps, member policy, usage, preferences hooks; EN/FR strings
- [x] 3.2 Settings → Members: member sheet for the owner
- [x] 3.3 Settings → My account: preferences and my usage
- [x] 3.4 Typecheck, lint, tests; Playwright check
