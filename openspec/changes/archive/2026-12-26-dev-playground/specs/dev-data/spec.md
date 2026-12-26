## ADDED Requirements

### Requirement: Members side by side
In development, the owner SHALL be able to open a page showing several household members next to
each other, each signed in on their own with their own simulated devices.

#### Scenario: Watch another member
- **WHEN** Olivier and Gisèle are side by side and Olivier adds a Family shopping item
- **THEN** Gisèle's side shows it once her shopping list is opened

### Requirement: Snapshots of the development data
The development tools SHALL save the development database and files under a name, list and delete
snapshots, and restore one. `pnpm dev:seed` SHALL save the fresh dataset as "seeded" and SHALL keep
the other snapshots. A restore SHALL bring back the fake services' state too, and SHALL keep the
person who asked signed in. Only databases named after the development database SHALL be touched.

#### Scenario: Go back to the fresh dataset
- **WHEN** the owner deletes data and restores "seeded"
- **THEN** the data is back without running `pnpm dev:seed`

#### Scenario: A snapshot this version can't open
- **WHEN** a restored snapshot comes from a newer version and the API doesn't start on it
- **THEN** the tools say so, and another snapshot can still be restored

### Requirement: Run now and outages
The development tools SHALL send the member's digest, check their mail, and send a test reminder on
demand. They SHALL simulate Telegram or WhatsApp being down for the household, its WhatsApp phone
being unlinked, and the member's mailbox or incoming mail being refused. Outages SHALL show on the
Dev button and end when the development server stops.

#### Scenario: Telegram down
- **WHEN** Telegram is down for the household and a member writes to the agent
- **THEN** no answer comes until Telegram is back
