## MODIFIED Requirements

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
