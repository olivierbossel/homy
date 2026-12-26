## ADDED Requirements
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

## MODIFIED Requirements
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
