# channels Specification

## Purpose
Lets members reach Homy from Telegram and WhatsApp: linking a chat, talking to the assistant,
sending files and confirming messages, and how admins set the channels up.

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
`annule`) SHALL cancel it, and the chat SHALL say what happened. A yes in a
voice message SHALL NOT send it: the chat SHALL ask for a written one. Otherwise the reply goes to
the assistant as usual.

#### Scenario: Yes sends
- **WHEN** the member has one waiting message and writes "oui"
- **THEN** the message is delivered and the chat confirms it was sent

#### Scenario: No cancels
- **WHEN** the member has one waiting message and writes "no"
- **THEN** the message is cancelled and nothing is delivered

#### Scenario: A spoken yes
- **WHEN** the member has a waiting message and says "oui" in a voice message
- **THEN** nothing is sent, and the chat asks them to write it

### Requirement: WhatsApp through a linked spare phone
When the installation runs the WhatsApp bridge, an admin SHALL connect the household's WhatsApp by
linking a spare phone as a device, with a QR code or a pairing code, without a Meta account. Messages
from that number's chats SHALL be handled like any other chat, and replies, follow-ups and digests
SHALL go out through the bridge.

#### Scenario: Pair with a QR code
- **WHEN** an admin starts WhatsApp setup and the bridge reports the device connected
- **THEN** the household's WhatsApp is connected in bridge mode with the phone's number shown

#### Scenario: Message through the bridge
- **WHEN** the bridge posts a correctly signed message from a linked member's number
- **THEN** the assistant answers as that member and the reply is sent through the bridge

#### Scenario: Forged bridge message
- **WHEN** a message arrives on the bridge route with a wrong signature
- **THEN** the server answers 401 and processes nothing

#### Scenario: No bridge
- **WHEN** the installation has no bridge configured
- **THEN** the app offers only the WhatsApp Business API setup and pairing answers 409

### Requirement: Guided channel setup
Household → Channels SHALL guide an admin through each channel in numbered steps, check each step
live (the Telegram token with Telegram, the WhatsApp pairing state), explain common mistakes, and end
with linking the admin's own chat to test it.

#### Scenario: Telegram wizard
- **WHEN** an admin pastes a bot token
- **THEN** Homy shows the bot's name, or says the token was refused, and offers to link their own chat

### Requirement: Link from a QR code or a button
A member's link code SHALL come with a link that opens the chat with the code typed in: a Telegram
`start` link, or a `wa.me` link when the household's WhatsApp number is known. The app SHALL show it
as a QR code on computers and as a button on phones, and SHALL say when the chat is linked.

#### Scenario: WhatsApp deep link
- **WHEN** a member creates a WhatsApp code in a household connected through the bridge
- **THEN** the code's link is `https://wa.me/<number>?text=link%20<code>`

### Requirement: Voice messages from a chat
A voice message from a linked Telegram or WhatsApp chat SHALL be written down with what the household
uses for voice and go to the assistant as that member's text. The reply SHALL quote what was heard
before the answer. The recording SHALL NOT be stored, nor land in the inbox. When nothing listens,
nobody speaks, or the message is longer than five minutes, the chat SHALL say so. A voice message from
a chat that is not linked SHALL NOT be listened to.

#### Scenario: Speak from Telegram
- **WHEN** a linked member says "add milk to the shopping list" in a voice message
- **THEN** the item is added, and the reply starts with those words

#### Scenario: Nothing listens
- **WHEN** voice is set to simple and a member sends a voice message
- **THEN** the chat asks them to write instead
