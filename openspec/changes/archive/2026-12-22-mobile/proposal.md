# Proposal

## Why

Most household paperwork arrives on a phone: a bill in the letterbox, a receipt at the till. The
app must run on iOS and Android and make "photograph it into Homy" a single tap.

## What Changes

- **Tauri mobile projects:**
  - Generate the iOS (Xcode) and Android (Gradle) projects under `src-tauri/gen`.
  - Add `pnpm` scripts to run and build them.
  - Write a guide covering the toolchains, signing, and how to point a phone at a dev server.
- **Scan from anywhere:**
  - The mobile dock gets a camera button. It opens the camera, or the photo or document picker,
    and sends every picked file to the inbox.
  - A toast links to the inbox.
  - The upload logic is shared with the inbox page.
- **The dock's Homy button** opens the assistant directly on phones, instead of the palette.
- **Responsive pass:**
  - `viewport-fit=cover` with safe-area padding around the notch and the home indicator.
  - A `theme-color` for the browser and system bars.
  - Inputs at 16px or larger on phones, so iOS does not zoom.
  - No horizontal overflow at 360px.

## Capabilities

### New Capabilities
- `mobile`: mobile builds, scan-to-inbox and phone layout guarantees.

## Non-goals

- Push notifications, a share-sheet extension, and offline mode (later).
- Publishing to the App Store or Play Store.
