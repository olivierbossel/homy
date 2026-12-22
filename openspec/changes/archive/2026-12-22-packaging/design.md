# Design

- **Build stages:**
  1. `node:22` builds the web app with pnpm, then `vite build`.
  2. `rust:1-bookworm` builds `homy-server` in release mode, with cache mounts for the cargo
     registry and the target directory.
  3. `debian:bookworm-slim` holds the binary, `/app/web` and `ca-certificates`. It runs as user
     `homy` (uid 10001).
- **Multi-arch:** `docker buildx build --platform linux/amd64,linux/arm64`. CI uses QEMU.
  Builders on a NAS can build their own arch only.
- **Same-origin web app:** when the page is not running inside Tauri and a production build is
  served, the default server URL is `window.location.origin`. No CORS setup is needed for the
  browser.
- **Secrets:** `POSTGRES_PASSWORD` is the only required variable; compose builds `DATABASE_URL`
  from it.
- **Backup format:** `homy-backup-YYYYMMDD-HHMMSS.tar.gz` containing `db.dump`, `files.tar` and
  `env`. Restoring stops Homy, recreates the database from the dump, restores the files and
  starts Homy again.
