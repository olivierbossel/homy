## ADDED Requirements

### Requirement: Log settings
Installation admins SHALL choose how many days logs are kept (1 to 365, 30 by default) and the disk
space they may take (1 GB by default). They SHALL be able to record everything for up to 24 hours, for
the installation or one household, after which the server goes back to normal by itself.

#### Scenario: Shorter retention
- **WHEN** an admin sets the retention to 7 days
- **THEN** older days are forgotten and their disk space is given back

#### Scenario: Out of range
- **WHEN** an admin sets the retention to 400 days
- **THEN** the response is 400
