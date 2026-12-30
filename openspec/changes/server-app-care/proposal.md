## Why
Homy Server starts, stops and shows the server, but leaves the rest to its owner: after a crash the household waits until
someone presses a button, its logs are gone once it closes, backups are files to keep track of by hand, and a new version
has to be downloaded and installed again.

## What Changes
- After a crash the server starts again by itself, three times with growing waits.
- Logs are kept in files, filtered by level, and their end shows under a failure.
- A list of backups: make, check, restore and delete them. `homy-server backups` and `homy-server check-backup`.
- Updates: the app finds a new version, installs it when asked, or by itself when the owner turned that on.

## Non-goals
- Backups on a schedule, or sent to a service; passwords on backups.
- Running before anyone logs in. Updates of the Homy app itself.

## Impact
- Specs: `server-app`, `packaging`, `platform-foundation`.
- Code: `apps/server/`, `homy-api` (`backup.rs`, `managed.rs`, `trace.rs`, `main.rs`), strings, the release workflows.
- New dependency: `tauri-plugin-updater`. Releases need an update key (`docs/releasing.md`).
