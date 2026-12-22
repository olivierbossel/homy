# Design

- **Camera without a plugin:**
  - `<input type="file" accept="image/*,application/pdf" capture>` opens the camera in iOS
    WKWebView and Android WebView. The Tauri shell needs no native plugin.
  - `NSCameraUsageDescription` and `NSPhotoLibraryUsageDescription` go in the iOS Info.plist.
  - Android's WebView file chooser is handled by Tauri's activity.
- **Server address:** a phone cannot reach `localhost`. The existing connect screen asks for the
  server address, and the server's default CORS origins already include `tauri://localhost` and
  `http://tauri.localhost`.
- **Dev on a device:** `TAURI_DEV_HOST` makes Vite listen on the LAN IP. This is already wired in
  `vite.config.ts`.
- **iOS zoom:** below the `sm` breakpoint, form controls get `font-size: 16px`.
