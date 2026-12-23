## MODIFIED Requirements

### Requirement: Statement import
The server SHALL import camt.053, camt.052, camt.054, OFX and CSV statements into an account. It
SHALL detect the format, columns, date format and number format by itself, and SHALL skip
transactions already imported. When the statement states a closing balance (camt `CLBD`, else
`CLAV`; OFX `LEDGERBAL`) it SHALL record it as the account's balance for that day. A statement with
a balance and no lines SHALL be accepted.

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

#### Scenario: Closing balance
- **WHEN** a camt.053 with a `CLBD` balance of 2500.00 CHF on 2026-12-10 is imported
- **THEN** the account's balance is 250000 as of 2026-12-10, from a statement

## ADDED Requirements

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

## REMOVED Requirements

### Requirement: Accounts and balances
**Reason**: An account's balance is no longer its opening balance plus its transactions.
**Migration**: See "Balances from the bank"; each account's previous balance is kept as a recorded
balance as of its last transaction.
