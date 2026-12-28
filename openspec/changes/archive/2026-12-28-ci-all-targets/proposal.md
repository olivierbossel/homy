## Why
Homy ships as a server, a server app, a desktop app and phone apps. Only the server is built by CI. Nobody noticed that the
iPhone app no longer linked: what isn't built and opened by a machine on every change breaks in silence.

## What Changes
- `apps.yml` builds every target from one commit, then tests each **as a household installs it**, against the server built in
  the same run: the server alone, Homy Server, the desktop app (Linux, macOS, Windows), iPhone and iPad, Android phone and
  tablet.
- `release.yml` builds with the same workflows and publishes everything, with checksums, only when all of it passed.
- Apple signing, notarization and TestFlight when the secrets are there; unsigned otherwise, and said so.
- The iOS and Android plugin tests join `apps.yml` and count.

## Non-goals
- Signing for Windows and Android stores; Macs with an Intel processor for the server.
- Real devices: the camera, the local network's permission and mobile data stay on the checklist of `docs/mobile.md`.

## Impact
- Specs: `packaging`.
- Code: `.github/workflows/`, `e2e/apps/`, `docs/releasing.md`.
