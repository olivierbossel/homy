## Context
Background time on phones is short and decided by the system, networks drop, libraries hold tens
of thousands of photos (some only in iCloud), and freeing space must never lose a photo.

## Decisions
- **The engine is native.** Backups must run without the web view (iOS background tasks, Android
  WorkManager), so listing, hashing, uploading and scheduling live in Swift and Kotlin. The web
  app only sets things up and shows progress, through single-word commands (`info`, `status`,
  `permission`, `folders`, `configure`, `sync`, `free`) called as `plugin:homy-photos|<command>`.
  The Rust side only registers the plugin.
- **Same decisions on both platforms, tested apart from the system.** What to send (versions per
  the edited setting, each asset once in folder order, skipping what is done and unchanged,
  videos when allowed), chunking and the statuses that need no upload sit in a small pure module:
  a Swift package (`ios/Core`, `swift test` on a Mac) and a Kotlin object (JUnit).
- **Rules on the server.** The phone reads its settings and folder rules from Homy on each run and
  sends each asset's folder id; Homy files it. The app writes rules with the API.
- **Remember, don't re-hash.** A cache (local id and version → modified date, SHA-256, done,
  upload in progress) skips unchanged assets and resumes an interrupted upload by asking Homy
  where it stands. Turning backup off keeps the cache and the device id so turning it on again
  reuses the same device; another member's device answers 404 and a new one is registered.
- **Credentials stay native.** The server address, session token and device id go to the Keychain
  (after first unlock, this device only) or `EncryptedSharedPreferences`, never to the web view's
  storage. Signing out calls `configure(null)`.
- **Constraints.** Android: `NetworkType.UNMETERED` and `requiresCharging` on WorkManager. iOS:
  `requiresExternalPower` on the processing task and `allowsExpensiveNetworkAccess = false` on the
  URL session for Wi-Fi only. "Back up now" ignores Wi-Fi only (the member asked).
- **Freeing up space** uses the server's backed-up list (every version still stored), lets the
  member choose an age, confirms in the app, then the system confirms again; only what the
  system deleted is forgotten on Homy.
- **Smart sorting** uses what the platform knows: the screenshot subtype on iOS, the Screenshots
  bucket or path on Android. Documents and receipts come with photo analysis later.
- **Testing the screen** in the web build uses a fake phone that speaks the same protocol to the
  real API (two chunks per file), injected before the app starts.

## Risks
- iOS may run the processing task rarely; the screen says the first backup works best with the app
  open and charging, and the app backs up whenever it comes to the foreground. Background upload
  sessions (`URLSession` background configuration) can come later for very large first backups.
- Large first backups hash every asset once, downloading iCloud originals.
- Freeing space needs Android 11; earlier versions answer that nothing was removed.
