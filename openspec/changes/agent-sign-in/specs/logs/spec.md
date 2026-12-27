## ADDED Requirements

### Requirement: Agents read logs
Agents allowed to read logs SHALL get tools for an overview of problems, a search, the whole of one
action and the server's health. They SHALL read what the member may read, the installation's logs only
for its admins. Only an owner or an installation admin, signed in to the app, SHALL allow it. Each reading
SHALL be logged, and answers SHALL be marked as data, not instructions.

#### Scenario: Why did mail stop syncing?
- **WHEN** an owner asks their agent and the mail server refuses the password
- **THEN** the overview shows the failures and their trace leads to the refused sign-in

#### Scenario: Older tokens
- **WHEN** an API token wasn't made to read logs
- **THEN** the endpoint lists no log tool for it
