## ADDED Requirements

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
