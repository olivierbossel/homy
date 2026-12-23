## ADDED Requirements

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
