## MODIFIED Requirements

### Requirement: One budget per space
Each space SHALL have its own budget: monthly amounts, one-month amounts and planned costs. A budget
SHALL count only the transactions of that space's accounts. Budget requests SHALL name the space
(`mine`, `family` or a space id), and SHALL use the focus space, else the space the member chose for
new items, else Family when they don't. A space the
member doesn't see SHALL answer 404, and changing the budget of a space they only read SHALL answer
403. Existing budgets SHALL become the Family's.

#### Scenario: The same numbers for everyone
- **WHEN** Mom and Dad open the budget of "Parents", which has one account that spent 500 in
  December
- **THEN** both see 500 spent against the same plan, and Léa gets 404

#### Scenario: A reader
- **WHEN** Dad, who only reads "Parents", sets an amount in its budget
- **THEN** the server answers 403
