## MODIFIED Requirements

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
