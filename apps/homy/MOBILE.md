# Homy on iOS and Android

The app is the same React code, wrapped by Tauri 2. The native projects live in
`src-tauri/gen/apple` (Xcode) and `src-tauri/gen/android` (Gradle) and are committed.

## Toolchains

| | iOS | Android |
| --- | --- | --- |
| Host | macOS with Xcode, CocoaPods, `xcodegen` | macOS, Linux or Windows |
| SDKs | Xcode command-line tools | Android Studio: SDK, NDK (27+), its bundled JDK |
| Rust targets | `rustup target add aarch64-apple-ios aarch64-apple-ios-sim` | `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android` |

For Android, export the paths (macOS example):

```bash
export ANDROID_HOME="$HOME/Library/Android/sdk"
export NDK_HOME="$ANDROID_HOME/ndk/$(ls "$ANDROID_HOME/ndk" | sort -V | tail -1)"
export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
```

## Run on a simulator or a phone

Start the API on a machine the phone can reach (`pnpm server`), then:

```bash
pnpm ios:dev                 # picks a simulator; `pnpm ios:dev "iPhone de Claire"` for a device
pnpm android:dev             # emulator or a USB-connected phone
```

On a physical device, Tauri serves the UI from your computer's LAN address (`TAURI_DEV_HOST`,
already wired in `vite.config.ts`). The first screen asks for the **Homy server address**: use
`http://<your-computer-LAN-IP>:8787`, not `localhost`. The phone must be on the same network.

## Release builds

```bash
pnpm ios:build               # needs an Apple development team: set it in Xcode or tauri.conf.json bundle.iOS.developmentTeam
pnpm android:build           # signed with the keystore configured in src-tauri/gen/android/keystore.properties
```

See Tauri's signing guides for the iOS provisioning profile and the Android keystore.

## Notes

- **Camera:** the dock's camera button and the inbox's "Take a photo" use the system camera and
  picker through the web view; no native plugin is needed. iOS permission texts are in
  `src-tauri/Info.ios.plist`.
- **Plain HTTP servers:** many self-hosted servers on a home network are `http://192.168.x.y`.
  Android allows clear-text traffic and iOS allows local networking for that. Prefer HTTPS
  (a reverse proxy) for anything reachable from outside your home.
- **CORS:** the server already accepts the app's origins (`tauri://localhost`,
  `http://tauri.localhost`). Add others with `HOMY_ALLOWED_ORIGINS`.
