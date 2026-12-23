## MODIFIED Requirements

### Requirement: Net worth
Money SHALL show the net worth of one space at the end of each of the last months, and today for
the current one. The space is the one the member names, or their default space. Net worth SHALL add
up, for each date, the latest stated balance on or before it of each of that space's accounts. A
loan SHALL count as a debt. Currencies SHALL NOT be converted: each currency has its own line.

#### Scenario: A loan
- **WHEN** checking was stated at 5000 on 31 October and 4500 on 30 November, and a loan at 3000
  on 30 November
- **THEN** net worth is 5000 for October and 1500 for November and December, whatever was booked
  in December

#### Scenario: Per space
- **WHEN** Ana has 999 in her own account and the Family accounts add up to 1500
- **THEN** Ana's Family net worth is 1500, the same as the owner's, and her own is 999

### Requirement: Month review
Money SHALL review a month of one space for the member: the space they name, or their default space
(also for the review sent to their chats). The review gives:
- total spending, against the month before and the space's budget;
- income and uncategorised spending;
- the top categories with last month's amounts;
- the three largest payments.

#### Scenario: November
- **WHEN** the member asks for November
- **THEN** they get November's spending, October's, and groceries first among the categories

## ADDED Requirements

### Requirement: Forecast and alerts by space
The forecast and the alerts SHALL cover every account the member sees, or only the accounts of one
space when the member names it.

#### Scenario: Only Parents
- **WHEN** Dad asks for the forecast of "Parents"
- **THEN** only the accounts of "Parents" are forecast
