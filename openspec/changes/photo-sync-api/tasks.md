## 1. Server
- [x] 1.1 Migration `0031_photo_sync.sql`: devices, folders, asset map, uploads
- [x] 1.2 `uploads.rs`: open, append at offset (409, repeated chunks), take with SHA-256 check, cancel, expiry purge
- [x] 1.3 `photos/devices.rs`: devices and settings, folder rules, check with content dedupe, take an asset (rule, Live Photo, smart sorting), backed-up list, forget
- [x] 1.4 Routes `/uploads` (no guests, 16 MB chunks) and `/devices` (Photos, no guests); purge in the storage schedule

## 2. Client
- [x] 2.1 `packages/core` device hooks and `deviceState`; regenerated API client
- [x] 2.2 Settings → Phone backup: list, state, forget with confirmation; EN/FR strings

## 3. Tests
- [x] 3.1 Integration: chunks and resume, 409, rule filing by year, check states, backed-up and `before`, deletion, expiry
- [x] 3.2 Integration: SHA mismatch, duplicates across phones, Live Photo, Screenshots album, Inbox, smart sorting off, forget
- [x] 3.3 Integration: privacy between members, rules on hidden albums, guests, size limit, forgetting a device keeps photos
- [x] 3.4 Unit: settings defaults, versions, SHA-256 check; `deviceState`
- [x] 3.5 e2e: phones in Settings, forget one, another member's phone hidden, guests without the tab
