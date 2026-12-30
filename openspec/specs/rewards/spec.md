# rewards Specification

## Purpose
Gives each member a page with what they can win (for chores, tasks, challenges, streaks and goals of the
family), what they have won, and their pocket money.

## Requirements

### Requirement: A page for each member
Every member except guests SHALL have a page with their balance, what they can win with its condition and progress, and
what they have won, the latest first. Parents (the owner and admins) SHALL open the pages of children; another adult's
page SHALL be private.

#### Scenario: A child's page
- **WHEN** a child opens Rewards
- **THEN** they see their balance, the chores, tasks and challenges they can win something with, and nobody else's page

#### Scenario: Another adult's page
- **WHEN** a parent asks for the page of another adult
- **THEN** the server answers 404

### Requirement: Prizes
A reward SHALL be an amount in the household's currency or something in words, one of the two, chosen when it is offered.
Money SHALL be added to the winner's balance. A prize in words SHALL be "to receive" until a parent, or who offered it,
marks it as given.

#### Scenario: Cinema tickets
- **WHEN** a child has won "Cinema tickets" and a parent marks them as given
- **THEN** the prize shows as received on the child's page, and the balance didn't change

#### Scenario: Both at once
- **WHEN** a reward is offered with an amount and words
- **THEN** the server answers 400

### Requirement: Who offers
Parents SHALL offer rewards to anyone, other adults to themselves only, and children to nobody.

#### Scenario: A child offers
- **WHEN** a child creates a challenge, or puts a reward on a task
- **THEN** the server answers 403

### Requirement: Challenges, streaks and family goals
A challenge SHALL be words, for one member or for anyone, with an optional count and an optional last day; a member says
when it is done. A streak SHALL be won each time a daily or weekly chore was done the given number of periods in a row.
A family goal SHALL be won by everyone, when a chore was done together the given number of times, or when a parent says that it
is reached.

#### Scenario: A counted challenge
- **WHEN** a child has read the fifth book of "Read 5 books"
- **THEN** it waits for a parent, and is won once the parent agrees

#### Scenario: A day is missing
- **WHEN** a chore was done three days, missed one, and done one more
- **THEN** a streak of four isn't won

#### Scenario: Approved late
- **WHEN** a parent approves the missing day afterwards
- **THEN** the streak is won, once

### Requirement: Winning
What a child wins SHALL wait for a parent; what an adult wins SHALL count at once. The same thing SHALL NOT be won twice
by the same member. Undoing SHALL remove a win that still waits; one that is won SHALL stay until a parent takes it back,
with its money.

#### Scenario: Undone and done again
- **WHEN** a task with 5.00 was won, is undone and completed again
- **THEN** the balance has 5.00 once

#### Scenario: Taken back
- **WHEN** a parent takes back a win of 5.00
- **THEN** the balance is 5.00 lower, and the win leaves the page

### Requirement: Pocket money
Each member who has a page SHALL have a balance made of entries (allowance, reward, gift, spend, correction). Parents
SHALL add money to a child's and set or stop a weekly or monthly allowance, paid on each payday. A child SHALL only note
spending. Other adults SHALL NOT see any child's pocket money.

#### Scenario: Allowance is paid on payday
- **WHEN** a parent sets an allowance whose first payday is today
- **THEN** the child's balance includes it, and the next payday moves a week or a month on

#### Scenario: Children only note spending
- **WHEN** a child adds a gift to their own pocket money
- **THEN** the request is refused with 403, while noting a spend lowers the balance

#### Scenario: Other adults see no pockets
- **WHEN** an adult member who is not a parent opens a child's pocket money
- **THEN** the server answers 404
