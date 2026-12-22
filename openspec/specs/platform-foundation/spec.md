# platform-foundation Specification

## Purpose
Defines the shared behaviour of the Homy server that every module relies on: configuration,
health reporting, the error format and the machine-readable API contract.

## Requirements

### Requirement: Configuration from environment
The server SHALL read its configuration (database URL, bind address, allowed origins, data
directory) from environment variables, optionally loaded from a `.env` file, and SHALL refuse to
start with a clear message when a required value is missing.

#### Scenario: Missing database URL
- **WHEN** the server starts without `DATABASE_URL`
- **THEN** it exits with a non-zero status and logs which variable is missing

### Requirement: Automatic database migrations
The server SHALL apply all pending database migrations at startup before accepting requests.

#### Scenario: Fresh database
- **WHEN** the server starts against an empty database
- **THEN** all migrations are applied and the server starts serving requests

### Requirement: Health endpoint
The server SHALL expose `GET /api/health` without authentication. It SHALL return 200 with the
server version and database status when the database is reachable, and 503 otherwise.

#### Scenario: Healthy server
- **WHEN** a client calls `GET /api/health` and the database is reachable
- **THEN** the response is 200 with `{"status":"ok","version":"<semver>","database":"ok"}`

### Requirement: Uniform error format
Every API error response SHALL have a JSON body `{"error":{"code":"<snake_case>","message":"<text>"}}`
and an HTTP status that matches the error kind (400 validation, 401 unauthorized, 403 forbidden,
404 not found, 409 conflict, 500 internal). Internal errors SHALL NOT leak internal details.

#### Scenario: Unknown route
- **WHEN** a client calls an unknown path under `/api`
- **THEN** the response is 404 with `error.code` = `not_found`

### Requirement: OpenAPI contract
The server SHALL publish an OpenAPI 3.1 document of all its endpoints at `GET /api/openapi.json`.

#### Scenario: Fetch contract
- **WHEN** a client calls `GET /api/openapi.json`
- **THEN** it receives a valid OpenAPI document that includes the health endpoint
