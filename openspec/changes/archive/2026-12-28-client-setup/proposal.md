## Why
A new phone or computer app opens on one empty field asking for a server address. Most people don't know it, and when it
fails they read one message whatever went wrong.

## What Changes
- The installed apps guide a person step by step: language, finding the server, checking it, confirming, signing in.
- Four ways to find it: servers of the home network, a QR code (phones, tablets), a `homy://` link, an address or code.
- The check names what is wrong (no answer, not Homy, certificate, `http` outside the home, too old) and how to fix it.
- A server with no account goes to the first account; an invitation in the link or QR code is filled in.
- Phones are offered Phone backup once after signing in.
- "Change server" is in Settings and runs the same steps.
- The QR code in Remote access is a `homy://connect` link, with the address and the pairing code.

## Non-goals
- Several servers side by side in one app. The browser on a server's own address: it keeps skipping all this.

## Impact
- Specs: `app-shell`, `remote-access`, `mobile`.
- Code: `packages/core/src/setup.ts`, `apps/homy/src/routes/connect.tsx`, `platform/setup.ts`, a `homy-discovery` plugin,
  the deep-link and barcode-scanner plugins, the native projects' settings; the server's announcement says its port.
