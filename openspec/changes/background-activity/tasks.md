## 1. Server
- [x] 1.1 Migration `0034_background_activity`
- [x] 1.2 `homy-jobs`: pause-aware claim, retry, cleanup, configurable first retry
- [x] 1.3 `activity.rs`: kinds registry, summary, list with labels, failed count, retry with item reset, dismiss, pause
- [x] 1.4 Routes and hourly cleanup; `HOMY_JOB_RETRY_SECS`

## 2. App
- [x] 2.1 Hooks and EN/FR strings
- [x] 2.2 Settings → Activity tab
- [x] 2.3 Sidebar alert and phone dock dot

## 3. Tests
- [x] 3.1 Unit test: every worker kind is registered
- [x] 3.2 Integration tests (`tests/activity.rs`)
- [x] 3.3 e2e (`e2e/tests/activity.spec.ts`)
