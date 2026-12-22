## ADDED Requirements

### Requirement: Channels per member
When chat channels are turned off for a member, they SHALL NOT be able to create a link code, and
messages from their linked chats SHALL get a short reply saying chat is turned off for them.

#### Scenario: Channels off
- **WHEN** a member whose channels are off requests a link code
- **THEN** the server answers 403
