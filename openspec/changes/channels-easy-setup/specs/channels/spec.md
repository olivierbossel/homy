## ADDED Requirements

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
