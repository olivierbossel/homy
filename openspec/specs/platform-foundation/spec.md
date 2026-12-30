# platform-foundation Specification

## Purpose
Defines the shared behaviour of the Homy server that every module relies on: configuration,
health reporting, the error format and the machine-readable API contract.

## Requirements

### Requirement: Configuration from environment
The server SHALL read each setting from the first place that has it: its command line, the environment (and a `.env`
file), `homy.toml`, then a default. `homy.toml` SHALL be read from `--config`, else `HOMY_CONFIG`, else the system's
folder for settings, and SHALL also accept any environment variable under `[env]`. An unknown option or a value that
makes no sense SHALL stop the server with a message naming it.

#### Scenario: Missing database URL
- **WHEN** a server built without the built-in database starts without `DATABASE_URL`
- **THEN** it exits with a non-zero status and logs which variable is missing

#### Scenario: The command line wins
- **WHEN** the file says port 9000 and the server starts with `--port 9001`
- **THEN** it listens on port 9001

#### Scenario: A mistake
- **WHEN** the server starts with `--prot 9001`
- **THEN** it exits with a non-zero status and names `--prot`

### Requirement: Automatic database migrations
The server SHALL apply all pending database migrations at startup before accepting requests.

#### Scenario: Fresh database
- **WHEN** the server starts against an empty database
- **THEN** all migrations are applied and the server starts serving requests

### Requirement: Health endpoint
The server SHALL expose `GET /api/health` without authentication. It SHALL return 200 with the server version and
database status when the database is reachable, and 503 otherwise. The answer SHALL say that this is Homy
(`"app":"homy"`), and SHALL give the server's name only when its owner chose one.

#### Scenario: Healthy server
- **WHEN** a client calls `GET /api/health` and the database is reachable
- **THEN** the response is 200 with `{"app":"homy","status":"ok","version":"<semver>","database":"ok"}`

#### Scenario: No name chosen
- **WHEN** nobody named the server
- **THEN** the answer has no name, and doesn't tell the computer's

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

### Requirement: Settings step by step
`homy-server setup` SHALL ask for the data folder, the port, who can connect, the name, and whether the apps find the
server at home and from anywhere, showing what is set now, and SHALL write `homy.toml`, readable by its owner only.

#### Scenario: Change the port
- **WHEN** an operator runs `homy-server setup`, answers `9001` for the port and presses Enter for the rest
- **THEN** only the port changes, and the server listens on 9001 the next time it starts

### Requirement: A server run by a program
With `--managed`, the server SHALL write what happens to it as one JSON object a line on stdout (starting, ready with its
addresses, tunnel, backup, why it could not start), SHALL take commands on stdin (stop, tunnel, backup, and activity, which it
answers with how long ago someone last changed something), and SHALL stop cleanly when stdin closes.

#### Scenario: The program dies
- **WHEN** the program that runs the server is killed
- **THEN** the server stops, and its database with it

#### Scenario: The port is taken
- **WHEN** another program listens on the port
- **THEN** the server says so with the reason `port`, before it touches the database
