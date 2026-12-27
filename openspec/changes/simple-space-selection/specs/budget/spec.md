## MODIFIED Requirements

### Requirement: Suggestions and history
The server SHALL suggest budgets from the average of the last 3 full months, and SHALL return
spending and income for recent months. Each suggestion SHALL name the space where the money was spent.

#### Scenario: Suggest from history
- **WHEN** Groceries spent 30000, 33000 and 36000 in September to November and the month is
  December
- **THEN** the suggestion for Groceries is 33000

### Requirement: One budget per space
Each space SHALL have its own budget: monthly amounts, one-month amounts and planned costs. A budget
SHALL count only the transactions of that space's accounts. A request MAY name a space
(`mine`, `family` or a space id). A budget read without one SHALL add up the budgets of the selected spaces,
each worked out on its own first, and SHALL give each category's part per space. A change without one SHALL
go to the budget of the space where the member's new items go. A space the
member doesn't see SHALL answer 404, and changing the budget of a space they only read SHALL answer
403. Existing budgets SHALL become the Family's.

#### Scenario: The same numbers for everyone
- **WHEN** Mom and Dad open the budget of "Parents", which has one account that spent 500 in
  December
- **THEN** both see 500 spent against the same plan, and Léa gets 404

#### Scenario: A reader
- **WHEN** Dad, who only reads "Parents", sets an amount in its budget
- **THEN** the server answers 403

#### Scenario: Two budgets added up
- **WHEN** Groceries is 50000 with 10000 carried over in Family and 20000 in Mine, and both are selected
- **THEN** Groceries has 80000 available, with a part for Family and a part for Mine
