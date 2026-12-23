## ADDED Requirements

### Requirement: Statements by email
A member SHALL be able to monitor an address for bank statements (`bank_statements`, needs Money).
Each camt, OFX, CSV or PDF attachment SHALL be read as a statement of the account with its IBAN
among the accounts the member sees; an unknown IBAN SHALL add an account in the member's own space.
The balance the statement states SHALL be recorded as the account's balance and its movements
imported without duplicates. A PDF SHALL be kept as a `statement` document in the account's space
when Documents is on.

#### Scenario: camt by email
- **WHEN** a member's bank emails a camt.053 for an IBAN they have no account for
- **THEN** an account named after the bank and the last four digits is added in their own space,
  with the statement's balance and movements, and other members don't see it

#### Scenario: PDF statement by email
- **WHEN** the bank emails a PDF whose text shows the IBAN and `Neuer Saldo per 22.12.2026 CHF
  1'954.90`
- **THEN** the account's balance is 195490 as of 2026-12-22 and the PDF is a statement document
  linked from that balance

#### Scenario: Nothing to read
- **WHEN** a PDF from the bank has no balance and no movements
- **THEN** the message is listed as failed with the reason
