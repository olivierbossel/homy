## MODIFIED Requirements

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
