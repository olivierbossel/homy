# subscriptions Specification

## Purpose
Tracks a household's recurring charges: what they cost, when they renew, and by when to cancel
them.

## Requirements

### Requirement: Track recurring charges
Members SHALL create, edit, delete and list subscriptions. Each subscription has a name, an amount in
minor units with a currency, an interval (week, month, quarter or year) with a count, an anchor
date, a status (active, paused or cancelled), and optional notice days, end date, Money category
(`category_id`, one of the household's categories), URL and notes. The former free-text category is
kept read-only.

#### Scenario: Create a monthly subscription
- **WHEN** a member adds "Netflix" at 2290 CHF minor units every month, anchored on 2026-01-15
- **THEN** on 2026-12-22 its next renewal is 2027-01-15 and its monthly cost is 2290

#### Scenario: Invalid interval
- **WHEN** a subscription is created with interval `daily` or a count below 1
- **THEN** the request is rejected with 400

#### Scenario: Category
- **WHEN** a member sets the Subscriptions category on "Netflix"
- **THEN** it is returned as its `category_id`; an id from another household is rejected with 400

### Requirement: Renewals and notice deadlines
The server SHALL compute each active subscription's next renewal on or after the client's day, and
its cancel-by date from the notice period.

#### Scenario: Month-end anchor
- **WHEN** a monthly subscription is anchored on 2026-01-31 and today is 2026-02-10
- **THEN** its next renewal is 2026-02-28

#### Scenario: Notice period
- **WHEN** a yearly subscription renews on 2027-03-01 with 30 notice days
- **THEN** its cancel-by date is 2027-01-30

### Requirement: Cost summary
The server SHALL total the monthly and yearly cost of active subscriptions per currency, and list
renewals and cancel-by deadlines in the next 30 days.

#### Scenario: Mixed intervals
- **WHEN** the household has 1200/month and 12000/year active, and 999/month paused
- **THEN** the monthly total is 2200 and the yearly total is 26400

### Requirement: Detect subscriptions from bills
The server SHALL suggest untracked recurring payees found in invoices and in outgoing transactions
that have regular intervals and stable amounts.

#### Scenario: Monthly bills
- **WHEN** Swisscom has bills of 8450, 8450 and 8990 one month apart, and no subscription matches
- **THEN** a suggestion for Swisscom, monthly, around 8450, is returned
- **AND** once a "Swisscom" subscription exists, the suggestion disappears

#### Scenario: Monthly card payments
- **WHEN** an account has outgoing "Netflix" transactions of −2290 one month apart
- **THEN** a monthly Netflix suggestion of 2290 is returned

### Requirement: Subscriptions live in spaces
A subscription SHALL belong to a space like any other item, and its cost SHALL be counted in the cost
summary only for the members who see it.

#### Scenario: A private subscription
- **WHEN** a member adds their own gaming subscription to their personal space
- **THEN** other adults do not see it and the household cost summary they see does not include it
