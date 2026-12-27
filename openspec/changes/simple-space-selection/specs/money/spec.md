## MODIFIED Requirements

### Requirement: Month review
Money SHALL review a month for the member over the space they name, or their selected spaces added
up (also for the review sent to their chats). The review gives:
- total spending, against the month before and the budget;
- income and uncategorised spending;
- the top categories with last month's amounts;
- the three largest payments.

#### Scenario: November
- **WHEN** the member asks for November
- **THEN** they get November's spending, October's, and groceries first among the categories

### Requirement: Net worth
Money SHALL show net worth at the end of each of the last months, and today for
the current one. It covers the space the member names, or their selected spaces added up. Net worth SHALL add
up, for each date, the latest stated balance on or before it of each account in them. A
loan SHALL count as a debt. Currencies SHALL NOT be converted: each currency has its own line.

#### Scenario: A loan
- **WHEN** checking was stated at 5000 on 31 October and 4500 on 30 November, and a loan at 3000
  on 30 November
- **THEN** net worth is 5000 for October and 1500 for November and December, whatever was booked
  in December

#### Scenario: Per space
- **WHEN** Ana has 999 in her own account and the Family accounts add up to 1500
- **THEN** Ana's Family net worth is 1500, the same as the owner's, and her own is 999

#### Scenario: Several spaces
- **WHEN** Ana selects Mine and Family, with 999 in her own account and 1500 in the Family accounts
- **THEN** her net worth is 2499
