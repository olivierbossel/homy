## 1. Server
- [x] 1.1 Migration `0022_digests.sql`
- [x] 1.2 `digests.rs`: settings, build (EN/FR), deliver to linked chats, `run_due` with atomic claim
- [x] 1.3 Routes `GET/PUT /me/digest`, `GET /me/digest/preview`, `POST /me/digest/send`
- [x] 1.4 Scheduler loop in `homy-api`
- [x] 1.5 Unit tests (due logic) and integration tests (`tests/digests.rs`, fake Telegram)

## 2. App
- [x] 2.1 Core hooks and EN/FR strings
- [x] 2.2 Settings → My account: digest frequency, hour, weekday, preview, send now

## 3. Tests
- [x] 3.1 E2E (`e2e/tests/digests.spec.ts`): set a daily digest and see the preview; no linked chat
