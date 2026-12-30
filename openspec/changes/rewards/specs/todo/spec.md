# todo

## ADDED Requirements

### Requirement: Rewards on tasks
A task, but not a sub-task, MAY carry a reward, offered under the rules of Rewards. Completing the task SHALL win it for the
assignee, else for who completed it; the task SHALL be completed at once, also while the win of a child waits for a
parent. A child's task that a parent completes SHALL be won at once. The next one of a repeating task SHALL carry the
same reward.

#### Scenario: A child completes a task
- **WHEN** a child completes a task with 5.00
- **THEN** the task is done, and 5.00 waits for a parent

#### Scenario: A visitor completes a task
- **WHEN** a visitor of a link completes a task with a reward
- **THEN** the win of its assignee waits for a parent; without an assignee nothing is won, and the link never shows
  a reward

#### Scenario: Rewards is turned off
- **WHEN** a member completes a task with a reward while Rewards is off
- **THEN** the task is done, and nothing is won
