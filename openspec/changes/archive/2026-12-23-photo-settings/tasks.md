## 1. Server
- [x] 1.1 Migration `0036_app_settings` and `homy-core::app_settings`
- [x] 1.2 `PhotoSettings` with defaults, validation, get and set (backfill, places)
- [x] 1.3 Apply the settings: analysis plan, places, events, duplicates, smart sorting, device uploads, default space, video conversion
- [x] 1.4 Routes `GET`/`PUT /photos/settings` and the people managers check

## 2. App
- [x] 2.1 Hooks, `useCanManagePeople` and EN/FR strings
- [x] 2.2 Photos settings sheet, hidden tabs, default nesting in the filing dialog
- [x] 2.3 `AppManifest.settings` link in Settings → Apps; "Off in Photos settings" in Settings → AI

## 3. Tests
- [x] 3.1 Unit tests: settings validation, events with a custom minimum and gap, video conversion off
- [x] 3.2 Integration test `household_photo_settings_shape_analysis_and_views`
- [x] 3.3 e2e `photo-settings.spec.ts`
