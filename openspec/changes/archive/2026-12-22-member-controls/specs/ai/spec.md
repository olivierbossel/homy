## ADDED Requirements

### Requirement: AI usage metering
Every AI call SHALL be recorded per household, member, month and kind (chat, scan, categorize),
with the call count and the input and output tokens the provider reports.

#### Scenario: A chat message is recorded
- **WHEN** a member sends a message to the assistant
- **THEN** their chat usage for the month grows by one message and the tokens used

### Requirement: AI limits
When AI is turned off for a member, or their monthly message limit is reached, the assistant SHALL
refuse with a message that names the limit and says the household owner can change it. When the
monthly scan limit is reached, uploads SHALL be kept and sent to review without AI reading, with a
note.

#### Scenario: Message limit reached
- **WHEN** a member with a limit of 1 message sends a second message in the same month
- **THEN** the server answers 409 saying the monthly assistant limit is reached
