# money Specification

## Purpose
Brings a household's accounts, budget, bills and recurring charges into one app, and builds on
them: companies, forecasts, alerts, reviews, savings goals, shared expenses, net worth and taxes.

## Requirements

### Requirement: Money app
The platform SHALL offer Money as one app that holds accounts and transactions, the budget, bills
and recurring charges. Its page SHALL have an overview and one section for each part at
`/money/accounts`, `/money/budget`, `/money/bills` and `/money/recurring`. The former paths
`/invoices`, `/subscriptions`, `/budget` and `/accounts` SHALL redirect to their section, keeping
their query.

#### Scenario: Old link
- **WHEN** a member opens `/invoices?open=<id>`
- **THEN** the app shows `/money/bills` with that bill open

#### Scenario: Overview
- **WHEN** a member opens `/money`
- **THEN** they see the balances of the accounts they can see, what is left to pay, this month's
  spending by category and the next renewals

### Requirement: Money turned off
When Money is off for the household or a member, every Money API route SHALL answer 404, its
assistant tools, Today card and calendar items SHALL disappear, and its pages SHALL say it is off.

#### Scenario: Off for a child
- **WHEN** a member becomes a child
- **THEN** Money is off for them and `GET /api/invoices` answers 404

### Requirement: Statements by email
A member SHALL be able to monitor an address for bank statements from any bank (`bank_statements`,
needs Money). Each camt, OFX, CSV or PDF attachment SHALL be read as a statement of one of the
accounts the member sees. The account is matched by:
- its IBAN or account number;
- for a masked number, the only account of the bank ending with its visible digits;
- for a file without a number, the bank's only account.

#### Scenario: No account number
- **WHEN** `no-reply@revolut.com` emails a CSV export without an account number, twice
- **THEN** one account "Revolut" holds the movements of both, without the reverted payments

### Requirement: Accounts added from emailed statements
An account an emailed statement names and Homy does not know SHALL be added in the member's own
space, in the statement's currency, and named after its bank. The bank comes from the IBAN, else
the statement, else the email sender.

#### Scenario: camt by email
- **WHEN** a member's bank emails a camt.053 for an IBAN they have no account for
- **THEN** an account named after the bank and the last four digits is added in their own space,
  with the statement's balance and movements, and other members don't see it

#### Scenario: A bank abroad
- **WHEN** N26 emails a camt.053 in EUR for a German IBAN
- **THEN** an account "N26 ···8901" in EUR is added with the statement's balance

### Requirement: What an emailed statement brings
The balance an emailed statement states SHALL be recorded as the account's balance and its
movements imported without duplicates. A PDF SHALL be kept as a `statement` document in the
account's space when Documents is on. A scanned PDF without text SHALL be read with the
household's local text recognition when it is set up.

#### Scenario: PDF statement by email
- **WHEN** the bank emails a PDF whose text shows the IBAN and `Neuer Saldo per 22.12.2026 CHF
  1'954.90`
- **THEN** the account's balance is 195490 as of 2026-12-22 and the PDF is a statement document
  linked from that balance

#### Scenario: Nothing to read
- **WHEN** a PDF from the bank has no balance and no movements
- **THEN** the message is listed as failed with the reason

### Requirement: Companies
Money SHALL link each transaction, bill, subscription and read document to one company, found by
its normalised name, whatever the wording. A member SHALL see a company only when something linked
to it is visible to them, and its spending only from accounts they see. A member SHALL be able to
rename a company, set its category (its transactions without a category, or sorted by the AI, take
it) and merge it into another, whose aliases then include its names.

#### Scenario: One company, many wordings
- **WHEN** transactions say `MIGROS LAUSANNE 1234` and `Migros`
- **THEN** both are linked to the same company, which has the Groceries category

#### Scenario: Private payee
- **WHEN** a member pays a doctor from an account in their own space
- **THEN** that company is not listed for other members and opening it answers 404

#### Scenario: Merge
- **WHEN** a member merges a company into another
- **THEN** its payments move there, and a later payment with its wording is linked there too

### Requirement: Paid bills found
An open bill SHALL be marked paid by a payment of the same amount and currency when the bill's QR
reference is in the bank line, or when the payment is to the same company within 10 days of the
bill's dates. One payment SHALL settle one bill. The bill SHALL show the payment and that it was
found automatically; reopening it SHALL undo the match for good.

#### Scenario: Same company and amount
- **WHEN** a bill of 350.00 from `Assura-Basis SA` is due 2026-12-20 and `ASSURA BASIS AG PRIMES`
  for -350.00 is booked on 2026-12-17
- **THEN** the bill is paid on 2026-12-17 by that payment, found automatically, and a second bill
  of the same amount due months later stays open

#### Scenario: Undone
- **WHEN** a member reopens a bill paid automatically
- **THEN** it stays open when Homy looks for payments again

### Requirement: Documents tagged by company
A document read with an issuer SHALL be linked to its company and tagged with the company's
category, or the category its payments usually have, unless a member chose its tags.

#### Scenario: Insurance letter
- **WHEN** a document issued by `Assura-Basis SA` is read
- **THEN** it is tagged `insurance` and listed under that company

### Requirement: Forecast
For each account the member sees with a stated balance, Money SHALL forecast the balance until the
end of the month, or the end of the next month during the last week of a month. The forecast
starts from the stated balance plus what was booked since. It adds, by day:
- open bills, each on its due day;
- subscription renewals;
- regular payments: income and expenses that came in two of the last three months with a steady
  amount, and haven't come yet this month.

#### Scenario: Salary after the insurance
- **WHEN** the bank stated 3000 on 5 December, 100 was spent on the 7th, a 15 renewal falls on the
  15th, a 4000 bill is due on the 20th, and a 5000 salary usually comes on the 25th
- **THEN** on 10 December the forecast starts at 2900, lists the renewal, the bill and the
  income, its lowest point is −1115 on the 20th, and it ends at 3885

### Requirement: Forecast result
The forecast SHALL report the lowest point with its day, and the end balance. It SHALL never
change the account's balance.

#### Scenario: The balance stays
- **WHEN** the forecast ends lower than the stated balance
- **THEN** the account still shows its stated balance

### Requirement: Warning balance
A member SHALL be able to set, change or remove a warning balance on an account they see. When
the forecast goes below it, the account SHALL show it and a `low_balance` alert SHALL be raised.

#### Scenario: Heading below
- **WHEN** the warning balance is 500 and the forecast's lowest point is −1115
- **THEN** the forecast says the account goes below and an alert names the account, −1115 and 500

### Requirement: Alerts
Money SHALL raise alerts, from the transactions the member sees, for:
- a category whose spending this month is above 1.5 times its average over the last three months
  and at least 50 above it;
- a company charging every month for two months or more, not yet a subscription;
- a regular charge or a subscription's charge that went up.

#### Scenario: What stands out
- **WHEN** groceries were 300 a month and are 600 this month, Digitec charged 49.90 twice, a
  1500 payment went to Apple, Spotify charged 12.90 three months in a row, and Netflix went from
  15.90 to 18.90
- **THEN** the member sees one alert of each kind

### Requirement: Alerts on payments and balances
Money SHALL also raise alerts, from the transactions the member sees, for:
- the same amount charged twice to the same company on one account within three days;
- a payment at or above the member's large amount;
- a balance heading below its warning balance.

#### Scenario: Private accounts
- **WHEN** Ana pays 2000 from her own account
- **THEN** she gets the large-payment alert and the owner doesn't

### Requirement: Dismissing and choosing alerts
Each Money alert has a stable key. A member SHALL be able to dismiss an alert for themselves, and
to turn off each kind and set the large amount in their Money settings.

#### Scenario: Dismissed and turned off
- **WHEN** the owner dismisses the double charge and turns off large payments
- **THEN** neither shows for them any more, and Ana still sees the double charge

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

### Requirement: Money in the chats
Every member with a linked chat, channels allowed and Money on SHALL get, once each:
- the alerts of the last three days, unless they turned that off;
- from 9:00 on the first three days of a month, the review of the month before, unless they turned
  that off.

#### Scenario: Once
- **WHEN** a large payment was made on 1 January and the member checks on 2 January at 10:00
- **THEN** they get one message with the alert and one with December's review, and nothing more
  on the next run

#### Scenario: Turned off
- **WHEN** the member turned alerts in chats off
- **THEN** a new large payment isn't sent to their chats

### Requirement: Money assistant tools
The assistant SHALL offer `money_overview`, `merchant_spending` and `forecast` to members with Money
on, from what the member sees.

#### Scenario: Asking about a company
- **WHEN** a member asks how much they spend at Migros
- **THEN** the assistant can call `merchant_spending` with "Migros" and gets the last 12 months,
  the recent payments, the bills and the recurring charges

### Requirement: Savings goals
A member SHALL be able to create, change and delete savings goals in the Family space or their
own. A goal has a name, a target above zero and an optional date. It may be linked to an account
the member sees; a Family goal SHALL only be linked to a Family account.

#### Scenario: Someone else's goal
- **WHEN** Ana creates a goal in her own space
- **THEN** the owner does not see it, and deleting it answers not found

### Requirement: Progress of a savings goal
A linked goal's saved amount SHALL be the account's latest stated balance, never a sum of
transactions. Without an account, it SHALL be the amount members enter. With a date, Money SHALL
show the amount needed each month to reach the target, the target month included.

#### Scenario: Following a savings account
- **WHEN** a goal of 6000 by 31 May is linked to an account stated at 1500 on 1 December
- **THEN** on 15 December the goal shows 1500 saved, 25 %, and 750 a month

### Requirement: Shared expenses
A member SHALL be able to record an expense paid by a household member, split equally between
chosen members or by exact shares that add up to the amount. It may come from a bank transaction
the member sees, taking its amount, payee and date. Each member's balance SHALL be what they paid
minus their shares, per currency. Money SHALL list the payments that settle the balances.

#### Scenario: Two expenses, then settling
- **WHEN** the owner pays 90 for three members and Ana pays 30 for the same three
- **THEN** the owner is owed 50, Ana owes 10, Leo owes 40, and Leo paying the owner 40 leaves only
  Ana's 10 to settle

### Requirement: Who settles shared expenses
Recording a payment between two members SHALL be allowed to either of them, and to the owner and
admins for anyone. Deleting a shared expense SHALL be allowed to whoever recorded or paid it, the
owner and admins.

#### Scenario: Not one's own payment
- **WHEN** Ana records Leo paying the owner
- **THEN** it is refused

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

### Requirement: Tax year
The owner and admins SHALL be able to set the household's tax country (CH, FR, DE, IT, ES, AT, BE,
GB or US) and, where it matters, its canton or state. For a year, Money SHALL group the payments
the member sees the way that country's return asks for them. Words in the payee come first, then
the category. Each group shows its total, its lines and where it goes in the return.

#### Scenario: A Swiss year
- **WHEN** the household is in Vaud and paid a VIAC 3a deposit, an Assura premium and a donation
  to the Red Cross
- **THEN** they show under pension, insurance and donations with their references, and a "Donner
  Bar" dinner is not a donation

### Requirement: Tax year report
The tax year report SHALL show each account's balance on December 31 and the documents behind the
figures, and SHALL export as CSV and PDF.

#### Scenario: Export the year
- **WHEN** a member exports the tax year as CSV or PDF
- **THEN** the file holds the report, with each account's balance on December 31

### Requirement: Tax notice
The notice "Indicative only. Check every figure and the current rules before you file anything."
(French: « À titre indicatif. Vérifiez chaque montant et les règles en vigueur avant toute
déclaration. ») SHALL always be visible with the tax year report, and SHALL be printed in every
export.

#### Scenario: A member
- **WHEN** a member opens the tax year
- **THEN** they see the notice and the report of what they see, and cannot change the country

### Requirement: Forecast and alerts by space
The forecast and the alerts SHALL cover every account the member sees, or only the accounts of one
space when the member names it.

#### Scenario: Only Parents
- **WHEN** Dad asks for the forecast of "Parents"
- **THEN** only the accounts of "Parents" are forecast
