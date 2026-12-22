# Proposal

## Why

Homy is for families running it on a home server, a NAS or a small VPS. Installing it should
take one command. Backups and upgrades should be boring.

## What Changes

- **One Docker image** (`linux/amd64` and `linux/arm64`) with the server and the built web app.
  - The server serves the web app at `/` (`HOMY_WEB_DIR`), so a browser pointed at Homy just
    works.
  - Hashed assets are cached for a year and `index.html` is revalidated.
  - The image runs as a non-root user, keeps its files in `/data`, and ships a
    `homy-server healthcheck` subcommand for Docker.
- **`deploy/`**:
  - `compose.yml` with Homy and Postgres (pgvector).
  - Optional profiles: `ollama` for local AI and `https` for Caddy with automatic certificates.
  - `.env.example` and a `Caddyfile`.
- **Backups:**
  - `deploy/backup.sh` writes one archive with the database dump (`pg_dump -Fc`), the stored
    files and the environment file. It keeps the last N archives and is safe to run from cron.
  - `deploy/restore.sh` puts an archive back.
- **Self-hosting guide** (`docs/self-hosting.md`): requirements, install, first account, AI
  setup, HTTPS, the apps, channels, backups and restore, upgrades, and a configuration
  reference.
- **CI:** a GitHub Actions workflow builds and publishes the multi-arch image on tags.

## Capabilities

### New Capabilities
- `packaging`: Docker image, deployment and backups.

## Non-goals

- Kubernetes charts and one-click NAS app-store packages (later).
