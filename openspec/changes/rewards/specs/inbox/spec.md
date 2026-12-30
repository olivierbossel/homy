# inbox

## ADDED Requirements

### Requirement: Rewards in the Inbox
While Rewards is on, the Inbox SHALL list for parents what a child has done to win a reward (approve, reject), and SHALL
tell a member what they have won until they say "Got it". A chore SHALL be one entry only, its own.

#### Scenario: A task with a reward
- **WHEN** a child completes a task with a reward and a parent approves it in the Inbox
- **THEN** the child has won it, their Inbox says so, and it waits nowhere

#### Scenario: Another member
- **WHEN** something a child won waits for a parent
- **THEN** an adult who isn't a parent has no entry about it
