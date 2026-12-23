## ADDED Requirements

### Requirement: One budget per space
Each space SHALL have its own budget: monthly amounts, one-month amounts and planned costs. A budget
SHALL count only the transactions of that space's accounts. Budget requests SHALL name the space
(`mine`, `family` or a space id), with the member's default space when they don't. A space the
member doesn't see SHALL answer 404, and changing the budget of a space they only read SHALL answer
403. Existing budgets SHALL become the Family's.

#### Scenario: The same numbers for everyone
- **WHEN** Mom and Dad open the budget of "Parents", which has one account that spent 500 in
  December
- **THEN** both see 500 spent against the same plan, and Léa gets 404

#### Scenario: A reader
- **WHEN** Dad, who only reads "Parents", sets an amount in its budget
- **THEN** the server answers 403

## MODIFIED Requirements

### Requirement: Spending against plan
For a month, the server SHALL report the spending of each category in a space's budget, over that
space's accounts. It SHALL count only household-currency transactions, exclude transfers, and let
refunds reduce spending. It SHALL also report the month's uncategorised spending, total income, and
totals.

#### Scenario: Month view
- **WHEN** Groceries has −4510 and −1820 in December, a refund of +500, and a −50000 transfer to
  savings
- **THEN** Groceries spent is 5830 and the transfer is not counted anywhere

#### Scenario: Private accounts
- **WHEN** Ana spent 700 from her own account and 300 from a Family account in December
- **THEN** the Family budget shows 300 spent for Ana and for the owner, and Ana's own budget shows 700
