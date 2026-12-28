# Homy on phones

The Homy app runs on iPhone, iPad and Android from the same code as the desktop app (Tauri 2).
On phones it adds **Phone backup**: the phone backs up the albums the member chooses to Homy, by
itself, and can free up space once photos are safe.

## Build

You need Rust with the mobile targets, Node and pnpm, plus:

- **iOS and iPadOS:** Xcode (26 or later), and an Apple developer team for builds on a device.
  `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`.
- **Android:** Android Studio (its JDK is enough: set `JAVA_HOME` to
  `/Applications/Android Studio.app/Contents/jbr/Contents/Home` on a Mac), the SDK, and NDK 27
  (`NDK_HOME`). `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`.

```sh
pnpm ios:dev                 # run on a simulator or a connected iPhone/iPad
pnpm android:dev             # run on an emulator or a connected phone
pnpm ios:build               # release builds
pnpm android:build
```

## Setting the app up

The first time, the app goes step by step: language, finding the server, checking it, confirming it,
signing in, then an offer to turn on Phone backup. The server is found on the home network, by the
QR code of **Installation → Remote access**, by a link, or by its address (plain
`http://192.168.x.y:8787` works at home; elsewhere it must be `https`, or a pairing code).

- The steps are in `packages/core/src/setup.ts` and `hooks/setup.ts`, and `apps/homy/src/routes/connect.tsx`.
- The native side is `apps/homy/src-tauri/plugins/homy-discovery`: servers of the network
  (`NWBrowser` on iOS, `NsdManager` on Android, `mdns-sd` on desktops) and why one doesn't answer.
- Android 17 keeps an app off the home network, its page included, until the member allows "nearby
  devices" (`ACCESS_LOCAL_NETWORK`). The app asks when it looks for servers, when it checks a home
  address, and when it opens with a server at home already saved. Without it, home addresses never
  answer; public addresses and the tunnel work.
- Links are `homy://connect?server=…&code=…&invite=…`. They never hold a session, and the app
  contacts nothing before the member confirms. To open one:
  `xcrun simctl openurl booted '<link>'` or `adb shell am start -d '<link>'`.
- `e2e/tests/setup.spec.ts` plays the native side in the web build.

## Phone backup

The native side lives in `apps/homy/src-tauri/plugins/homy-photos`:

- `ios/`: Swift, with PhotoKit. Folders are the phone's albums and smart albums (Recents is the
  whole library). Backups run when the app opens, when new photos arrive while it is open, and in
  the background through `BGProcessingTask` (iOS decides when; with "Only while charging", it waits
  for power). A file larger than one chunk (8 MB, a video mostly) is handed to a background
  URLSession: iOS goes on sending it while the app is suspended or closed, in one streamed
  `PUT /api/uploads/{id}/rest`, and the next run registers it. Live Photos send their still, then
  their video. Edited photos follow the device
  setting (as edited, as taken, or both). iCloud originals are downloaded when needed.
- `android/`: Kotlin, with MediaStore. Folders are MediaStore buckets (Camera, Screenshots,
  WhatsApp Images…). WorkManager runs a backup every hour and when new media arrive, on Wi-Fi only
  (an unmetered network) and while charging when the member asks. Photos keep their location
  (`ACCESS_MEDIA_LOCATION`). Freeing up space needs Android 11 or later.

Both send through Homy's resumable uploads in 8 MB chunks, so a dropped connection resumes where it
stopped, and ask Homy first what it already has (by SHA-256), so nothing is sent twice. The server
address, session and device are kept in the Keychain (iOS) or encrypted preferences (Android),
never in the web view. Signing out stops backup on the phone.

The app talks to the plugin through the `PhoneBackupAdapter` of `packages/core`
(`apps/homy/src/platform/phone-backup.ts`); e2e tests swap in a fake phone
(`e2e/tests/phone.ts`) that speaks the same protocol.

### Tests

```sh
pnpm test:ios-plugin         # XCTest: what to send, chunks, SHA-256 (runs on a Mac)
pnpm test:android-plugin     # JUnit: the same rules on Android (after one `pnpm android:build`)
pnpm test:android-plugin:jvm # the same JUnit tests of Plan.kt on a plain JVM, no Android build
pnpm e2e -- phone-backup     # the Phone backup screen with the fake phone
```

CI (`apps.yml`) runs both, then builds the app and uses it on an iPhone and an iPad simulator, and on
an Android phone and tablet emulator: it opens, gets its server's address, signs in, shows Today, and is
still signed in when it opens again. To do the same here, against a `homy-server` you built:

```sh
pnpm ios:build --debug --target aarch64-sim --features e2e
HOMY_SERVER_BIN=<homy-server> node e2e/apps/homy.mjs ios \
  apps/homy/src-tauri/gen/apple/build/arm64-sim/Homy.app <simulator id>
```

The `e2e` feature gives the tests a way into the page (`src-tauri/src/driver.rs`). Nothing that ships has it.

### Checklist on real devices

Run it on an iPhone, an iPad and an Android phone before a release.

0. **Setup.** Install the app on a phone that never had it. iOS asks for the local network: allow it,
   and the server shows in the list. Start again (Settings → Change server) with the QR code of Remote
   access at home, then on mobile data: it connects through the tunnel. Refuse the camera, then the
   local network: the address still works, and the app says why the camera doesn't open.

1. **First backup.** Settings → Phone backup → Allow access → Turn on. Keep the app open and the
   phone charging. The count goes up to the number of photos in Recents/Camera; Photos in Homy
   shows them with their dates and places.
2. **Rules.** Turn on another album, send it to a Homy album sorted by year, in the Family space.
   Back up now: its photos land in `Album › year`, visible to the family.
3. **Background.** Take a photo, lock the phone and leave it charging on Wi-Fi. Within the hour
   (Android) or when iOS allows (often overnight), it appears in Homy without opening the app.
4. **Large video in the background (iOS).** Back up now with a long video waiting, then lock
   the phone as soon as it starts. The video keeps uploading; open the app later and it appears
   in Homy.
5. **Wi-Fi only.** On mobile data with Wi-Fi only on, nothing is sent in the background; Back up
   now still sends.
6. **Live Photo and video.** A Live Photo plays its motion in Homy; a 4K HEVC video plays in the
   browser.
7. **Edited photo (iOS).** Edit a photo after it was backed up: with "As edited", the edit is sent.
8. **Duplicates.** A photo already uploaded by hand isn't sent again; a second phone with the same
   photos finds them backed up.
9. **Smart sorting.** A screenshot goes to the private Screenshots album.
10. **Free up space.** Free up "Any time": the system asks to confirm; the photos leave the phone
   and stay in Homy. Photos deleted in Homy are never freed from the phone.
11. **Sign out.** Signing out stops backup; signing in as another member starts their own.
