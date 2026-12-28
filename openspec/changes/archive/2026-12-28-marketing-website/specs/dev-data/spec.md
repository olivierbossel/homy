## ADDED Requirements

### Requirement: Demo family
The development data SHALL include an invented English-speaking family, for public screenshots, in a database, folder and port of its own.

#### Scenario: Seeding the demo family
- **WHEN** a developer runs `pnpm dev:seed` with `HOMY_DEV_DATASET=demo`
- **THEN** the demo family is rebuilt and the usual development data is untouched
