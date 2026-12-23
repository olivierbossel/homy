# money Specification

## Purpose
TBD - created by archiving change money-app. Update Purpose after archive.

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
A member SHALL be able to monitor an address for bank statements from any bank
(`bank_statements`, needs Money). Each camt, OFX, CSV or PDF attachment SHALL be read as a
statement of one of the accounts the member sees. The account is matched by:
- its IBAN or account number;
- for a masked number, the only account of the bank ending with its visible digits;
- for a file without a number, the bank's only account.

An unknown account SHALL be added in the member's own space, in the statement's currency, and named
after its bank. The bank comes from the IBAN, else the statement, else the email sender. The balance
the statement states SHALL be recorded as the account's balance and its movements imported without
duplicates. A PDF SHALL be kept as a `statement` document in the account's space when Documents is
on. A scanned PDF without text SHALL be read with the household's local text recognition when it
is set up.

#### Scenario: camt by email
- **WHEN** a member's bank emails a camt.053 for an IBAN they have no account for
- **THEN** an account named after the bank and the last four digits is added in their own space,
  with the statement's balance and movements, and other members don't see it

#### Scenario: A bank abroad
- **WHEN** N26 emails a camt.053 in EUR for a German IBAN
- **THEN** an account "N26 ···8901" in EUR is added with the statement's balance

#### Scenario: No account number
- **WHEN** `no-reply@revolut.com` emails a CSV export without an account number, twice
- **THEN** one account "Revolut" holds the movements of both, without the reverted payments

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
