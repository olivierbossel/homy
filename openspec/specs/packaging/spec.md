# packaging Specification

## Purpose
TBD - created by archiving change packaging. Update Purpose after archive.

## Requirements

### Requirement: Single-image deployment
The project SHALL provide a Docker image that serves the API and the web app on one port, and a
compose file that runs it with Postgres.

#### Scenario: Open Homy in a browser
- **WHEN** an operator runs `docker compose up -d` in `deploy/` and opens `http://<host>:8787`
- **THEN** the web app loads, talks to the same origin, and offers to create the first account

#### Scenario: Client-side routes
- **WHEN** a browser requests `/settings` directly
- **THEN** the server answers with the web app's `index.html`, while unknown `/api/*` paths still
  get JSON 404s

### Requirement: Backups
The project SHALL provide scripts to back up and restore the database and the stored files
together.

#### Scenario: Back up and restore
- **WHEN** an operator runs `deploy/backup.sh` and later `deploy/restore.sh <archive>`
- **THEN** the documents, bills and settings are back as they were at backup time
