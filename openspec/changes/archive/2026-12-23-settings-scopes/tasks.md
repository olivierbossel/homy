## 1. Core
- [x] 1.1 `settings.ts`: sections per page, role and apps; old tab mapping; unit tests
- [x] 1.2 EN/FR strings for both pages, the menu entry and the new hints

## 2. App
- [x] 2.1 Split settings.tsx into household, tokens, account (preferences, digest, usage) and UI parts
- [x] 2.2 Channels: household setup and personal Messaging
- [x] 2.3 Layout, index and section routes for `/settings` and `/household`
- [x] 2.4 `AppManifest.preferences`; Documents, Photos and Calendar gears link to Settings
- [x] 2.5 Household settings in the sidebar, the More sheet and the command palette
- [x] 2.6 Links into Settings use the new paths

## 3. Tests
- [x] 3.1 e2e `settings.spec.ts`: both pages, member, admin, old links, gears, phone
- [x] 3.2 Existing e2e specs moved to the new paths and pages
