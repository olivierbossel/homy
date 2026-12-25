# accounts Specification

## Purpose
Brings bank accounts into Homy: importing statements, sorting transactions into categories,
pairing transfers and keeping balances, each account visible only to the members of its space.

## Requirements

### Requirement: Statement import
The server SHALL import camt.053, camt.052, camt.054, OFX, CSV and PDF statements into an account.
It SHALL detect the format, columns, date format and number format by itself, and SHALL skip
transactions already imported.

#### Scenario: Swiss CSV
- **WHEN** a `;`-separated CSV with columns `Datum;Buchungstext;Belastung;Gutschrift` and dates
  like `03.12.2026` is imported
- **THEN** debits become negative amounts, and the count of imported transactions is returned

#### Scenario: Overlapping re-import
- **WHEN** the same statement is imported twice
- **THEN** the second import adds nothing and reports every row as a duplicate

#### Scenario: Identical rows
- **WHEN** a file has two identical coffee purchases on the same day
- **THEN** both are imported

### Requirement: Closing balance of a statement
When the statement states a closing balance (camt `CLBD`, else `CLAV`; OFX `LEDGERBAL`) the server
SHALL record it as the account's balance for that day. A statement with a balance and no lines
SHALL be accepted. A PDF statement SHALL give its closing balance from its text (and with AI, when
set up, its movements), and SHALL be kept as a `statement` document linked from that balance when
Documents is on.

#### Scenario: Closing balance
- **WHEN** a camt.053 with a `CLBD` balance of 2500.00 CHF on 2026-12-10 is imported
- **THEN** the account's balance is 250000 as of 2026-12-10, from a statement

#### Scenario: PDF statement
- **WHEN** a PDF whose text ends with `Neuer Saldo per 22.12.2026 CHF -120.50` is imported
- **THEN** the account's balance is -12050 from a statement, linked to the kept PDF

### Requirement: Categories and rules
Each household SHALL have expense, income and transfer categories, with defaults created on first
use. Rules SHALL map text found in a transaction's payee or description to a category. When a user
re-categorises a transaction with "remember", a rule SHALL be created and applied to the matching
uncategorised transactions.

#### Scenario: Remember a correction
- **WHEN** a member sets "Migros" transactions' category to Groceries with remember enabled
- **THEN** a rule `migros → Groceries` exists and the other uncategorised Migros transactions are
  categorised by `rule`

### Requirement: AI categorisation
When AI is configured, the server SHALL categorise the remaining uncategorised transactions in the
background and SHALL never overwrite a category set by a user or a rule.

#### Scenario: Batch categorisation
- **WHEN** an import leaves uncategorised transactions and AI is ready
- **THEN** a job assigns existing categories to them, marked `ai`

### Requirement: Transfers between own accounts
After an import, the server SHALL pair an outgoing and an incoming transaction of opposite amounts
in two different household accounts, at most 3 days apart, as a transfer.

#### Scenario: Savings transfer
- **WHEN** checking has −50000 on 2026-12-01 and savings has +50000 on 2026-12-02
- **THEN** both share a transfer id and the Transfer category

### Requirement: Balances from the bank
Members SHALL manage accounts with a kind and currency. The balance of an account SHALL be the latest
balance recorded for it, by date: the closing balance of an imported statement or a balance a member
entered for a day. It SHALL never be computed from transactions. The account SHALL also report the
sum and count of the transactions booked after that date, apart from the balance. A member SHALL be
able to list, enter and delete the recorded balances of an account they see.

#### Scenario: Movements after the statement
- **WHEN** a statement states 250000 on 2026-12-10 and a transaction of −1500 is booked on 2026-12-12
- **THEN** the account's balance is 250000 as of 2026-12-10, with −1500 in 1 movement since

#### Scenario: Entered by hand
- **WHEN** a member enters 248500 for 2026-12-12
- **THEN** the balance is 248500 with nothing since; deleting it brings back 250000

#### Scenario: New account
- **WHEN** a member adds an account with a current balance of 5000
- **THEN** that balance is recorded for today as entered by hand

### Requirement: Private and Family accounts
An account SHALL live in the Family space or in a member's own space, chosen when it is created
(the member's default space otherwise) and changeable later. Only members who see the account SHALL
see it, its balances and its transactions; everything else answers 404 or is left out of lists and
totals.

#### Scenario: Another member's account
- **WHEN** Ana adds an account in her own space and spends 700 from it
- **THEN** the owner doesn't see the account or the transaction, and `GET /api/accounts/{id}`
  answers 404 for them

#### Scenario: Shared later
- **WHEN** Ana moves the account to the Family
- **THEN** everyone sees it
