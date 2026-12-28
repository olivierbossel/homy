## Why
`homy-server` is a program for a terminal. Most people who have a computer at home that could hold their household's data
don't use one: they expect an app to install, a window that says it works, and an icon that stays.

## What Changes
- **Homy Server**, a desktop app for Linux, macOS (Apple silicon) and Windows, with the server inside.
- First steps: language, data folder, port and who can connect, starting with the computer and reach from anywhere, then
  the household is created in the browser.
- A window: how the server is, its addresses, the QR code and pairing code for the apps, options, logs, backup, restore.
- An icon in the menu bar or tray: status, open Homy, start, stop, quit.

## Non-goals
- Running before anyone logs in: a computer without a screen runs the binary as a service.
- Moving a data folder; several servers; managing households (that is in Homy itself).

## Impact
- Specs: a new `server-app` capability.
- Code: `apps/server/` (Tauri), strings in `packages/core`, `e2e/tests/server-app.spec.ts`, docs.
