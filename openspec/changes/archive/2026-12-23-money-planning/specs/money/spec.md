## ADDED Requirements

### Requirement: Savings goals
A member SHALL be able to create, change and delete savings goals in the Family space or their
own. A goal has a name, a target above zero and an optional date. It may be linked to an account
the member sees; a Family goal SHALL only be linked to a Family account. A linked goal's saved
amount SHALL be the account's latest stated balance, never a sum of transactions. Without an
account, it SHALL be the amount members enter. With a date, Money SHALL show the amount needed
each month to reach the target, the target month included.

#### Scenario: Following a savings account
- **WHEN** a goal of 6000 by 31 May is linked to an account stated at 1500 on 1 December
- **THEN** on 15 December the goal shows 1500 saved, 25 %, and 750 a month

#### Scenario: Someone else's goal
- **WHEN** Ana creates a goal in her own space
- **THEN** the owner does not see it, and deleting it answers not found

### Requirement: Shared expenses
A member SHALL be able to record an expense paid by a household member, split equally between
chosen members or by exact shares that add up to the amount. It may come from a bank transaction
the member sees, taking its amount, payee and date. Each member's balance SHALL be what they paid
minus their shares, per currency. Money SHALL list the payments that settle the balances.
Recording a payment between two members is allowed to either of them, and to the owner and
admins for anyone. Deleting an expense is allowed to whoever recorded or paid it, the owner and
admins.

#### Scenario: Two expenses, then settling
- **WHEN** the owner pays 90 for three members and Ana pays 30 for the same three
- **THEN** the owner is owed 50, Ana owes 10, Leo owes 40, and Leo paying the owner 40 leaves only
  Ana's 10 to settle

#### Scenario: Not one's own payment
- **WHEN** Ana records Leo paying the owner
- **THEN** it is refused

### Requirement: Net worth
Money SHALL show net worth at the end of each of the last months, and today for the current one.
It SHALL add up the latest stated balance on or before each date of the accounts the member
sees. A loan SHALL count as a debt. Currencies SHALL NOT be converted: each currency has its own
line.

#### Scenario: A loan
- **WHEN** checking was stated at 5000 on 31 October and 4500 on 30 November, and a loan at 3000
  on 30 November
- **THEN** net worth is 5000 for October and 1500 for November and December, whatever was booked
  in December

### Requirement: Tax year
The owner and admins SHALL be able to set the household's tax country (CH, FR, DE, IT, ES, AT,
BE, GB or US) and, where it matters, its canton or state. For a year, Money SHALL group the
payments the member sees the way that country's return asks for them. Words in the payee come
first, then the category. Each group shows its total, its lines and where it goes in the return.
The report SHALL show each account's balance on December 31 and the documents behind the figures,
and SHALL export as CSV and PDF.

The notice "Indicative only. Check every figure and the current rules before you file anything."
(French: « À titre indicatif. Vérifiez chaque montant et les règles en vigueur avant toute
déclaration. ») SHALL always be visible with the report, and SHALL be printed in every export.

#### Scenario: A Swiss year
- **WHEN** the household is in Vaud and paid a VIAC 3a deposit, an Assura premium and a donation
  to the Red Cross
- **THEN** they show under pension, insurance and donations with their references, and a "Donner
  Bar" dinner is not a donation

#### Scenario: A member
- **WHEN** a member opens the tax year
- **THEN** they see the notice and the report of what they see, and cannot change the country
