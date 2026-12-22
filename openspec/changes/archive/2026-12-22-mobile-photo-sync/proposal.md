## Why
Members want the photos on their iPhone, iPad or Android phone backed up to Homy by themselves,
filed in the right albums, and their phone freed up once the photos are safe. The server API is
ready (`photo-sync-api`); the phones need the native side and a screen to set it up.

## What Changes
- A Tauri mobile plugin, `homy-photos`, with a native backup engine:
  - **iOS and iPadOS** (Swift, PhotoKit): albums and smart albums, Live Photos (still, then
    video), edited versions, iCloud originals, background runs with `BGProcessingTask`, new photos
    noticed while the app is open, and deleting through PhotoKit (iOS confirms).
  - **Android** (Kotlin, MediaStore): buckets, location kept in photos, WorkManager every hour and
    on new media with Wi-Fi-only and charging constraints, deleting through
    `MediaStore.createDeleteRequest` (Android confirms).
  - Both: ask Homy what it has by SHA-256, send the rest through resumable uploads in 8 MB chunks,
    resume interrupted uploads, report progress; settings kept in the Keychain or encrypted
    preferences.
- A platform adapter (`PhoneBackupAdapter`) in `packages/core` with hooks to turn backup on and
  off, edit rules and settings, back up now and free up space; signing out stops backup.
- **Settings → Phone backup** on phones: access, on/off with the space for new photos, progress,
  Wi-Fi only, charging only, videos, smart sorting (screenshots), edited versions (iOS), each
  album's switch, Homy album, date pattern and space with a live example, and freeing up space by
  age with a confirmation.
- `docs/mobile.md`: builds, how backup works, native tests and a device checklist.

## Impact
- `apps/homy/src-tauri/plugins/homy-photos` (Rust, Swift, Kotlin); app `Cargo.toml`, `lib.rs`,
  capability and iOS `Info.ios.plist` (photo library text, background processing).
- `packages/core/src/apps/phone-backup.ts`; `apps/homy/src/platform/phone-backup.ts`,
  `src/routes/settings-phone.tsx`, `src/main.tsx`.
- Root scripts `test:ios-plugin`, `test:android-plugin`.
