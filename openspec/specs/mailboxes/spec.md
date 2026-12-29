# mailboxes Specification

## Purpose
Picks up what matters from the email addresses a member connects, as each member chooses, and
shows it to that member only.

## Requirements

### Requirement: Connect an email address
A member SHALL connect an email address only through a connected account that has the mail
service:
- IMAP over TLS with a password (a preset or "Other server");
- Google or Microsoft sign-in, when the installation has that provider's OAuth client.

The connection SHALL be tested before it is saved, and the password or token SHALL be stored
sealed with the server key on the connection. Guests SHALL NOT connect addresses.

#### Scenario: Wrong password
- **WHEN** a member connects an account for mail with a password the IMAP server refuses
- **THEN** the request is rejected with 400 and the server's message, and nothing is saved

#### Scenario: Provider not configured
- **WHEN** a member starts Google sign-in and the installation has no Google client
- **THEN** the server answers 409

#### Scenario: Private network
- **WHEN** the installation doesn't allow private networks and the IMAP host resolves to 10.0.0.5
- **THEN** the account is rejected with 400

### Requirement: One way to add an address
There SHALL be no other way to add an email address than a connected account: no Settings → Email
section, no `POST /api/mailboxes`, and no email-only sign-in. Turning the connection's mail
service off SHALL remove the address.

#### Scenario: Old ways in
- **WHEN** a client posts an address to `/api/mailboxes` or starts `/api/mailboxes/oauth/google`
- **THEN** the server refuses it (405 or 404) and nothing is saved

#### Scenario: Old link
- **WHEN** a member opens Settings → Email (`/settings/email` or `?tab=email`)
- **THEN** Settings → Connected accounts opens

### Requirement: Addresses are private to the member
A member's addresses and the messages picked up from them SHALL be visible and manageable only by
that member. Other members, the owner included, SHALL get 404.

#### Scenario: Owner opens a member's address
- **WHEN** the owner requests the messages of another member's address
- **THEN** the server answers 404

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

### Requirement: Read new messages in the background
Homy SHALL check each address that isn't paused every 5 minutes as a background job, and when
the member checks its connected account now. The first check SHALL read the chosen number of
past days (0 by default: only new mail). A message SHALL be handled at most once. A failed check
SHALL be shown on the address and retried an hour later.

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
In Settings → Connected accounts, the row of an account with mail SHALL show its address:
- the status, last check and last error;
- what it picks up, which the member can change along with the folder, and pause or resume;
- the last 50 messages that matched a monitor and what they produced: inbox items or, for bank
  statements, the account, the balance and its day, the number of movements imported, and
  whether the account was added.

The row's menu SHALL repeat "What to pick up".

#### Scenario: Message without attachment
- **WHEN** a matching message has no PDF or image
- **THEN** it is listed as ignored and nothing is sent to the inbox

#### Scenario: Statement result
- **WHEN** a bank statement is picked up
- **THEN** its message shows the account, the stated balance and the movements imported

#### Scenario: Change what an address picks up
- **WHEN** a member opens "What to pick up" on an account's mail and turns on documents
- **THEN** the address monitors documents from then on

### Requirement: Pick the mail folder
A member SHALL be able to pick the folder an address reads among the folders its mail server lists,
shown as a tree with readable names. Folders that hold no mail themselves SHALL only be opened.
Only the address's member SHALL list its folders.

#### Scenario: An accented folder
- **WHEN** the member picks `Maison/Reçus`
- **THEN** the address reads that folder from the next check

#### Scenario: Someone else's address
- **WHEN** another member asks for the address's folders
- **THEN** the API answers 404
