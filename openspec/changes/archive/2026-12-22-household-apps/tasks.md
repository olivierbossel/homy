## 1. Server
- [x] 1.1 `apps` registry (`AppId`, `AppSet`, `requires`, catalog) and migration `0015_apps.sql`
- [x] 1.2 Move each app's core code into `homy-core/src/apps/<id>/` with re-exports
- [x] 1.3 Move each app's routes into `homy-api/src/routes/apps/` and tag routers with their `AppId`
- [x] 1.4 Load enabled apps in `authenticate`; `Auth` answers 404 for disabled apps
- [x] 1.5 `Household.apps` / `apps_setup_done`, `PUT /households/current/apps` (owner), `GET /apps/catalog`
- [x] 1.6 Split assistant tools per app; filter tools, calls and overview by enabled apps (chat, MCP, channels)
- [x] 1.7 Soft links: calendar range and ICS feed, contact activity, inbox routing
- [x] 1.8 Tests in `tests/apps.rs`

## 2. Client
- [x] 2.1 `packages/core`: app list, dependency rules, `useEnabledApps`, `useSetApps`, strings (EN/FR)
- [x] 2.2 Move app pages into `apps/homy/src/apps/<id>/` with manifests; registry + `useModules`
- [x] 2.3 Nav, dock, palette and Today follow enabled apps; disabled app page
- [x] 2.4 Settings → Apps tab and the first-run picker
- [x] 2.5 Regenerate the API client; typecheck, lint, tests, screenshots
