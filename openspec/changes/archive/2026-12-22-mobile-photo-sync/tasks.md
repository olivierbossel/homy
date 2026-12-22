## 1. Plugin
- [x] 1.1 `homy-photos` Tauri plugin: Rust registration, permissions, app wiring and capability
- [x] 1.2 iOS: PhotoKit folders and assets, export with iCloud, Live Photos and edits, engine, Keychain, cache, `BGProcessingTask`, change observer, delete
- [x] 1.3 Android: MediaStore buckets and assets, location, engine, encrypted preferences, cache, WorkManager (periodic and new media), delete request
- [x] 1.4 Shared rules as pure code with XCTest and JUnit tests
- [x] 1.5 iOS `Info.ios.plist`: photo library text, background processing task

## 2. App
- [x] 2.1 `PhoneBackupAdapter`, provider and hooks in `packages/core` (on/off, settings, rules, sync, free up, session)
- [x] 2.2 Tauri adapter and detection at startup
- [x] 2.3 Settings → Phone backup on phones: access, on/off, progress, settings, album rules with examples, free up space; EN/FR

## 3. Tests and docs
- [x] 3.1 Unit: `mergeFolders`; XCTest and JUnit for the plan
- [x] 3.2 e2e with a fake phone: turn on, rules into an album by year, back up, free up, off and on, sign out
- [x] 3.3 iOS simulator and Android builds
- [x] 3.4 `docs/mobile.md`: builds, how it works, tests, device checklist
