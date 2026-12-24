## ADDED Requirements

### Requirement: One place for accounts
Settings → Connected accounts SHALL be the only place a member connects, renews, checks and
disconnects an account that gives Homy mail or calendars. Apps SHALL link there instead of
offering their own forms. The mail of an account SHALL show in its row, as the mailboxes spec
describes under "What was picked up".

#### Scenario: Mail of an account
- **WHEN** a member has an account with mail
- **THEN** its row shows the address and what it picks up, and "Picked up" lists its messages

#### Scenario: From Calendar
- **WHEN** a member wants calendars of an account they haven't connected
- **THEN** Calendar sends them to Settings → Connected accounts
