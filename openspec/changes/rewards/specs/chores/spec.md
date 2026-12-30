# chores

## MODIFIED Requirements

### Requirement: Chores
Parents (the owner and admins) SHALL manage chores with a title, an optional assignee, an
optional reward (money or words) and a repeat (daily, weekly, once). Members SHALL tick a chore for the current
period; a child's tick SHALL wait for a parent's approval, and anyone else's SHALL count at once. While Rewards is on,
the reward SHALL go to the assignee, else to who ticked it.

#### Scenario: A child's tick waits for a parent
- **WHEN** a child ticks a chore assigned to them
- **THEN** the chore shows as waiting, and parents see it under "To approve"

#### Scenario: Approval pays the reward
- **WHEN** a parent approves a child's tick on a chore with a reward
- **THEN** the child has won it, and an amount is added to their balance

#### Scenario: An adult's chore
- **WHEN** an adult ticks a chore with a reward
- **THEN** they have won it at once

#### Scenario: Paid once
- **WHEN** a parent undoes an approved chore and it is done again in the same period
- **THEN** its reward isn't paid a second time

#### Scenario: Only parents manage chores
- **WHEN** a member who is not the owner or an admin tries to create a chore
- **THEN** the request is refused with 403

#### Scenario: Periods
- **WHEN** a daily chore was done yesterday
- **THEN** it is open again today; a weekly chore stays done until the next Monday

## REMOVED Requirements

### Requirement: Pocket money
**Reason**: Pocket money belongs to everything that can be won, not only to chores.
**Migration**: It is in the `rewards` capability, with its history and the same routes.
