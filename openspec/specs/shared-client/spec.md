# shared-client Specification

## Purpose
Defines the platform-agnostic client layer every Homy client (Tauri app, future React Native app)
reuses, so behaviour stays identical across platforms.

## Requirements

### Requirement: Platform independence
The shared client package SHALL NOT depend on browser, DOM or Tauri APIs. Platform services
(storage, device language) SHALL be injected by each app.

#### Scenario: Lint guard
- **WHEN** code in the shared package references `window`, `document`, `localStorage` or similar globals
- **THEN** the lint check fails

### Requirement: Generated API contract
Client API types SHALL be generated from the server's OpenAPI document, and every API error SHALL
surface as a typed error carrying the HTTP status, error code and message.

#### Scenario: Error surface
- **WHEN** the server answers with `{"error":{"code":"conflict","message":"..."}}` and 409
- **THEN** the client throws an error with status 409, code `conflict` and that message

### Requirement: Money and date formatting
The shared package SHALL format integer minor-unit amounts with their currency and locale, parse
common user inputs ("1'184.40", "1 184,40") into minor units, and compute calendar-day
differences.

#### Scenario: Swiss input
- **WHEN** a person types "1'184.40" for a CHF amount
- **THEN** it is stored as 118440 minor units
