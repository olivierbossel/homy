# Proposal

## Why

Every Homy module (documents, invoices, budget, ...) needs one self-hosted HTTP server that the
apps and agents share. This change sets up that server: configuration, database, error model,
health checks and a published OpenAPI contract.

## What Changes

- Rust cargo workspace in `server/` with crates `homy-api` (HTTP binary), `homy-core` (domain and
  errors) and `homy-db` (Postgres pool and migrations).
- Configuration from environment variables (`.env` supported).
- Postgres 17 + pgvector through `docker-compose.yml`. Migrations run on startup.
- A uniform JSON error format, `GET /api/health`, and `GET /api/openapi.json`.
- Request tracing, CORS for the app, and graceful shutdown.

## Capabilities

### New Capabilities
- `platform-foundation`: server configuration, health, error format and the OpenAPI contract.

### Modified Capabilities
- None.

## Non-goals

- Authentication (`auth-households`) and any business module.
- Production Docker image of the server (`packaging`).

## Impact

New `server/` workspace, `docker-compose.yml`, `.env.example`.
