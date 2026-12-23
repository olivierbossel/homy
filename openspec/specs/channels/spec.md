# channels Specification

## Purpose
TBD - created by archiving change channels. Update Purpose after archive.

## Requirements

### Requirement: Link a chat to a member
A member SHALL link a Telegram or WhatsApp chat to their account with a one-time code from the
app. Messages from chats that are not linked SHALL only get linking instructions.

#### Scenario: Link with a code
- **WHEN** a member creates a code and sends `/start <code>` to the household's Telegram bot
- **THEN** the chat is linked to that member and the bot confirms

#### Scenario: Unknown chat
- **WHEN** a chat that is not linked sends a message
- **THEN** the bot replies with how to link and the message is not processed

#### Scenario: Expired or reused code
- **WHEN** a code is older than 15 minutes or was already used
- **THEN** linking fails with a message to create a new code

### Requirement: Talk to the assistant from a chat
Text from a linked chat SHALL go to the assistant as that member, and the answer SHALL be sent
back. `/new` SHALL start a fresh conversation.

#### Scenario: Ask from Telegram
- **WHEN** a linked member writes "add milk to the list"
- **THEN** the assistant runs and its final answer is sent to the chat

### Requirement: Send files to the inbox from a chat
Photos and documents from a linked chat SHALL be stored in the member's inbox, and the chat SHALL
receive what Homy read once processing ends.

#### Scenario: Photo of a bill
- **WHEN** a linked member sends a photo
- **THEN** an inbox item is created with the source `agent`, and the reply names the kind, payee,
  amount and due date that were extracted

### Requirement: WhatsApp webhook security
The WhatsApp webhook SHALL answer Meta's verification challenge only with the right verify token
and SHALL reject events whose signature does not match the app secret.

#### Scenario: Forged event
- **WHEN** a POST arrives with a wrong `X-Hub-Signature-256`
- **THEN** the server answers 401 and processes nothing

### Requirement: Channels per member
When chat channels are turned off for a member, they SHALL NOT be able to create a link code, and
messages from their linked chats SHALL get a short reply saying chat is turned off for them.

#### Scenario: Channels off
- **WHEN** a member whose channels are off requests a link code
- **THEN** the server answers 403

### Requirement: Albums of pages from Telegram
Photos sent together on Telegram (one `media_group_id`) SHALL be handled as one message with
one reply. When Documents is on, the sender scans chat photos, and a page outline is found in
every photo, they SHALL become one scanned PDF in the inbox, with a page per photo. Otherwise each
photo SHALL become its own inbox item. The album's caption SHALL be the note.

#### Scenario: A three-page lease
- **WHEN** a linked member sends three photos of a lease's pages as one album, captioned "Bail"
- **THEN** one inbox item is created: a three-page scanned PDF with the note "Telegram · <name>: Bail"
- **AND** the chat gets one "reading" reply

#### Scenario: Holiday photos
- **WHEN** a linked member sends an album of photos without a page in them
- **THEN** each photo becomes its own inbox item

### Requirement: Confirm a message from a chat
When a linked member has exactly one message waiting for confirmation, a chat reply of yes
(`yes`, `oui`, `send`, `envoie`) SHALL send it and a reply of no (`no`, `non`, `cancel`,
`annule`) SHALL cancel it, and the chat SHALL say what happened. Otherwise the reply goes to the
assistant as usual.

#### Scenario: Yes sends
- **WHEN** the member has one waiting message and writes "oui"
- **THEN** the message is delivered and the chat confirms it was sent

#### Scenario: No cancels
- **WHEN** the member has one waiting message and writes "no"
- **THEN** the message is cancelled and nothing is delivered
