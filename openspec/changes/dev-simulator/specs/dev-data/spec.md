## ADDED Requirements

### Requirement: Simulated devices
In development, the web app SHALL offer the owner a Dev button that opens simulated WhatsApp,
Telegram and mail devices acting for the signed-in member. Messages and files sent from a chat
device SHALL reach Homy the way the real channel delivers them, and Homy's messages SHALL show in
the device. The mail device SHALL show the mail Homy sent to the member and deliver mail to their
fake mailbox. A device whose channel is not set up, or whose chat is not linked, SHALL offer to
do it.

#### Scenario: Ask the agent on WhatsApp
- **WHEN** a member with a linked chat sends a message from the WhatsApp device
- **THEN** the agent's answer shows in the device

#### Scenario: Send a photo
- **WHEN** a member sends a photo from the Telegram device
- **THEN** it is in their Inbox

#### Scenario: Chat not linked
- **WHEN** a member opens a device for a channel they have not linked and chooses to link it
- **THEN** a link code is sent from the chat and the device can be used

### Requirement: Open the app as a member
In development, the owner SHALL be able to open a new tab signed in as any member of the
household, guests included. That tab SHALL see and do what the member can, SHALL name the
simulated member, and SHALL stay that member after a reload. The owner's tab SHALL keep its
session, language and theme.

#### Scenario: Open as a child
- **WHEN** the owner opens a tab as Fanny
- **THEN** the tab shows Fanny's Homy in French, and the owner's tab is still the owner's in English

### Requirement: Development tools stay in development
The development tools SHALL NOT be part of a built app or of the Homy server. Their API SHALL
listen on loopback only and SHALL refuse requests from any page other than the development app.

#### Scenario: Built app
- **WHEN** the app is built
- **THEN** the output holds none of the development tools

#### Scenario: Another website
- **WHEN** a page from another origin asks the development API for a session
- **THEN** it answers 403
