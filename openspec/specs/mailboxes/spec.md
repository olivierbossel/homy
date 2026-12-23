# mailboxes Specification

## Purpose
TBD - created by archiving change mailboxes. Update Purpose after archive.

## Requirements

### Requirement: Connect an email address
A member SHALL connect an email address through a connected account that has the mail service:
- IMAP over TLS with a password (a preset or "Other server");
- Google or Microsoft sign-in, when the installation has that provider's OAuth client.

The connection SHALL be tested before it is saved, and the password or token SHALL be stored
sealed with the server key on the connection. Guests SHALL NOT connect addresses. Adding an
address from Settings → Email SHALL create the connection, and removing the address SHALL turn
the connection's mail service off.

#### Scenario: Wrong password
- **WHEN** a member adds an IMAP address with a password the server refuses
- **THEN** the request is rejected with 400 and the server's message, and nothing is saved

#### Scenario: Provider not configured
- **WHEN** a member starts Google sign-in and the installation has no Google client
- **THEN** the server answers 409

#### Scenario: Private network
- **WHEN** the installation doesn't allow private networks and the IMAP host resolves to 10.0.0.5
- **THEN** the address is rejected with 400

### Requirement: Addresses are private to the member
A member's addresses and the messages picked up from them SHALL be visible and manageable only by
that member. Other members, the owner included, SHALL get 404.

#### Scenario: Owner opens a member's address
- **WHEN** the owner requests the messages of another member's address
- **THEN** the server answers 404

### Requirement: Choose what to monitor
Each address SHALL have a list of monitors, each with a kind and optional sender and subject words.
A kind SHALL be offered only while its app is on for the household and the member:
`bank_statements` and `bills` need Money, `documents` needs Documents. A message SHALL be handled by
the first matching monitor, in that order of kinds. A new address SHALL start with `bills` when it is
offered.

#### Scenario: Sender filter
- **WHEN** an address monitors bills from `assura` and a message from `factures@assura.ch` arrives
  with a PDF
- **THEN** the PDF becomes an inbox item with source `email` owned by the member
- **AND** a message from another sender is not picked up

#### Scenario: App turned off
- **WHEN** Money is turned off for the household
- **THEN** `bank_statements` and `bills` are no longer offered and their monitors don't pick up
  messages

### Requirement: Read new messages in the background
Homy SHALL check each address that isn't paused every 5 minutes as a background job, and on demand.
The first check SHALL read the chosen number of past days (0 by default: only new mail). A message
SHALL be handled at most once. A failed check SHALL be shown on the address and retried an hour
later.

#### Scenario: Same message twice
- **WHEN** a check runs again after a message was handled
- **THEN** no new inbox item is created

#### Scenario: Look back
- **WHEN** a member connects an address with 30 days to look back and it has a matching bill from
  10 days ago
- **THEN** the first check sends that bill to the inbox

#### Scenario: Paused
- **WHEN** a member pauses an address
- **THEN** it is not checked until it is resumed

### Requirement: What was picked up
For each address the member SHALL see the status, last check, last error, and the last 50 messages
that matched a monitor with what they produced: inbox items, or for bank statements the account,
the balance and its day, the number of movements imported and whether the account was added.

#### Scenario: Message without attachment
- **WHEN** a matching message has no PDF or image
- **THEN** it is listed as ignored and nothing is sent to the inbox

#### Scenario: Statement result
- **WHEN** a bank statement is picked up
- **THEN** its message shows the account, the stated balance and the movements imported
