## Why
CI on `main` has been failing, for two real bugs: `homy-server backup` gives up when a file grows while it is copied, and
Installation can jump back to Logs after the admin chose another tab. The version is also written in a dozen files that
nothing compares. The other platforms (server on Windows, Homy Server, desktop and phone apps in CI) need a base that
can be trusted.

## What Changes
- A backup made while the server runs takes each file as long as it was when its copy began.
- The address of Installation holds the tab on screen.
- `node scripts/version.mjs` sets one version for the server and every app; unit tests and releases check it.

## Non-goals
- New platforms: the next changes.

## Impact
- Specs: `packaging`, `instance`.
- Code: `homy-api/src/backup.rs`, `routes/admin.tsx`, `scripts/version.mjs`, `release.yml`.
