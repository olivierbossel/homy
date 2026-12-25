# chores Specification

## Purpose
Lets parents share out household chores and keep each child's pocket money, with a parent's
approval where it is needed.

## Requirements

### Requirement: Chores
Parents (the owner and admins) SHALL manage chores with a title, an optional assignee, an
optional reward and a repeat (daily, weekly, once). Members SHALL tick a chore for the current
period; a child's tick SHALL wait for a parent's approval, and anyone else's SHALL count at once.

#### Scenario: A child's tick waits for a parent
- **WHEN** a child ticks a chore assigned to them
- **THEN** the chore shows as waiting, and parents see it under "To approve"

#### Scenario: Approval pays the reward
- **WHEN** a parent approves a child's tick on a chore with a reward
- **THEN** the reward is added to the child's pocket money

#### Scenario: Only parents manage chores
- **WHEN** a member who is not the owner or an admin tries to create a chore
- **THEN** the request is refused with 403

#### Scenario: Periods
- **WHEN** a daily chore was done yesterday
- **THEN** it is open again today; a weekly chore stays done until the next Monday

### Requirement: Pocket money
Each child SHALL have a pocket money balance made of entries (allowance, reward, gift, spend,
correction). Parents SHALL add money and set or stop a weekly or monthly allowance, paid on each
payday. A child SHALL see their own balance and only note spending. Other adults SHALL NOT see
any child's pocket money.

#### Scenario: Allowance is paid on payday
- **WHEN** a parent sets an allowance whose first payday is today
- **THEN** the child's balance includes it, and the next payday moves a week or a month on

#### Scenario: Children only note spending
- **WHEN** a child adds a gift to their own pocket money
- **THEN** the request is refused with 403, while noting a spend lowers the balance

#### Scenario: Other adults see no pockets
- **WHEN** an adult member who is not a parent opens pocket money
- **THEN** they see no pockets, and a child's entries answer 404
