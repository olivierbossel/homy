## MODIFIED Requirements

### Requirement: Choose what to monitor
Each address SHALL have a list of monitors, each with a kind and optional sender and subject words.
A kind SHALL be offered only while its app is on for the household and the member:
`invitations` needs Calendar, `bank_statements` and `bills` need Money, `documents` needs Documents. A
message SHALL be handled by the first matching monitor, in that order of kinds; `invitations` SHALL only
match messages that carry an invitation to an event or its cancellation. A new address SHALL start with
`invitations` and `bills` when they are offered.

#### Scenario: Sender filter
- **WHEN** an address monitors bills from `assura` and a message from `factures@assura.ch` arrives
  with a PDF
- **THEN** the PDF becomes an inbox item with source `email` owned by the member
- **AND** a message from another sender is not picked up

#### Scenario: App turned off
- **WHEN** Money is turned off for the household
- **THEN** `bank_statements` and `bills` are no longer offered and their monitors don't pick up
  messages

#### Scenario: An invitation
- **WHEN** an address monitors invitations and documents from anyone, and a message with an invitation arrives
- **THEN** the invitation waits in the member's Inbox, and other messages are read for documents
