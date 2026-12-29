## ADDED Requirements

### Requirement: What others did is told
The Inbox SHALL tell a member that an item was shared with them (by "Share…", by a guardian's answer, or by a
move to another space in Files), that they were added to a space, and that a task was given to them, each
with who did it, until they open it or say "Got it". Only members who didn't see the item before SHALL be told, never guests. Items added
directly to a space SHALL NOT be told. Items of one kind that someone shares to the same space within ten
minutes SHALL be one entry. What the member can't see any more, and a task
that is done or no longer theirs, SHALL NOT be listed. A member SHALL be able to leave
the space from its entry, after a confirmation.

#### Scenario: A list shared with one person
- **WHEN** a member shares a shopping list with Ana
- **THEN** Ana's Inbox says who shared it, and nobody else's does

#### Scenario: Already seen
- **WHEN** an item that Ana sees in a shared space is then shared with the whole Family
- **THEN** the other members are told, and Ana isn't

#### Scenario: Taken back
- **WHEN** the item goes back to its owner before the member read about it
- **THEN** it isn't in the member's Inbox any more

#### Scenario: Added to a space
- **WHEN** a member is added to the space "Book club"
- **THEN** their Inbox says so, and they can open it, say "Got it" or leave

#### Scenario: A task given
- **WHEN** a member gives Ana a task of a shared list
- **THEN** Ana's Inbox says who gave it, until she opens it, says "Got it" or the task is done
