## ADDED Requirements

### Requirement: One-month amounts
Members SHALL be able to set a category's amount for a single month on top of its monthly amount,
and to clear it. Removing a category's budget SHALL also remove its one-month amounts.

#### Scenario: A bigger December
- **WHEN** Groceries is 50000 a month and December is set to 70000
- **THEN** December's Groceries plan is 70000 and November's is 50000
- **AND** after clearing December, December's plan is 50000

### Requirement: Planned costs
Members SHALL be able to add, change and delete planned costs. Each cost has:
- a name;
- an expense category;
- a positive amount;
- a due month;
- a repeat: once or yearly;
- and whether it is spread.

A cost SHALL be planned in its due month. A spread cost SHALL instead be planned in equal parts
over the months from its start to the due month, with the rounding in the due month.

#### Scenario: Yearly insurance saved monthly
- **WHEN** a yearly cost of 120000 due in February is spread, and it was created in December
- **THEN** December, January and February each plan 40000 for its category

#### Scenario: A one-off
- **WHEN** a 30000 ski weekend is planned once in January
- **THEN** January's Leisure plan includes 30000, and no other month's does

#### Scenario: Invalid cost
- **WHEN** a cost has a zero amount, an empty name or an income category
- **THEN** the request is rejected with 400

### Requirement: Rollover
A category's budget SHALL optionally carry over what is left, or what was overspent. The carry
counts from the month rollover was turned on, at most 12 months back, and is added to what is
available in the month.

#### Scenario: Leftover carried
- **WHEN** Groceries is 50000 with rollover on, and 40000 was spent the month it was turned on
- **THEN** the next month has 10000 carried and 60000 available
- **AND** with rollover off, nothing is carried

### Requirement: Month details
For each category with a plan, carry or spending, the month view SHALL report:
- the monthly amount;
- the one-month amount;
- the planned costs;
- the carry;
- what is available;
- what has been spent;
- last month's spending;
- for the current month, a projection of the month's spending at its pace so far.

It SHALL list the month's uncategorised spending on the accounts the member sees, so a member can
categorise it from the budget.

#### Scenario: Projection
- **WHEN** 12000 is spent by day 15 of a 30-day month
- **THEN** the projection is 24000

#### Scenario: Sorting
- **WHEN** a member gives an uncategorised transaction the Groceries category from the budget
- **THEN** it leaves the uncategorised list and counts in Groceries
- **AND** a transaction on another member's private account is never listed
