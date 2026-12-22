# accounts Specification

## Purpose
TBD - created by archiving change accounts-transactions. Update Purpose after archive.

## Requirements

### Requirement: Accounts and balances
Members SHALL manage accounts with a kind, currency and opening balance. The balance of an account
SHALL be its opening balance plus the sum of its transactions.

#### Scenario: Balance after transactions
- **WHEN** an account opens at 100000 and has transactions of −2500 and +500000
- **THEN** its balance is 597500

### Requirement: Statement import
The server SHALL import camt.053, OFX and CSV statements into an account. It SHALL detect the
format, columns, date format and number format by itself, and SHALL skip transactions already
imported.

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
