# budget Specification

## Purpose
TBD - created by archiving change budget. Update Purpose after archive.

## Requirements

### Requirement: Monthly category budgets
Members SHALL set a monthly amount for any expense category, and SHALL be able to remove it.

#### Scenario: Set and remove
- **WHEN** a member sets Groceries to 80000
- **THEN** the month view lists Groceries with planned 80000
- **AND** after removing it, Groceries is listed only if it has spending, with no plan

#### Scenario: Not an expense category
- **WHEN** a budget is set on an income or transfer category
- **THEN** the request is rejected with 400

### Requirement: Spending against plan
For a month, the server SHALL report each category's spending over the accounts the member sees,
counting only household-currency transactions, excluding transfers, and with refunds reducing
spending. It SHALL also report the month's uncategorised spending, total income, and totals.

#### Scenario: Month view
- **WHEN** Groceries has −4510 and −1820 in December, a refund of +500, and a −50000 transfer to
  savings
- **THEN** Groceries spent is 5830 and the transfer is not counted anywhere

#### Scenario: Private accounts
- **WHEN** Ana spent 700 from her own account and 300 from a Family account in December
- **THEN** Ana's December spending is 1000 and the owner's is 300

### Requirement: Suggestions and history
The server SHALL suggest budgets from the average of the last 3 full months, and SHALL return
spending and income for recent months.

#### Scenario: Suggest from history
- **WHEN** Groceries spent 30000, 33000 and 36000 in September to November and the month is
  December
- **THEN** the suggestion for Groceries is 33000
