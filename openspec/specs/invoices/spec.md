# invoices Specification

## Purpose
Tracks a household's bills, from Swiss QR-bills or entered by hand, and shows what is due and
when.

## Requirements

### Requirement: Track bills
Members SHALL create, edit, delete and list invoices. Each invoice has a payee, an amount in minor
units with a currency, optional dates, a reference and IBAN, and a status of open, paid or
cancelled.

#### Scenario: Create and pay
- **WHEN** a member creates an invoice for Swisscom of 8450 CHF minor units, due 2026-12-31, and
  then marks it paid
- **THEN** its status is `paid`, with `paid_on` set to today

#### Scenario: Validation
- **WHEN** an invoice is created with a negative amount or a currency that is not 3 letters
- **THEN** the request is rejected with 400

### Requirement: What is due
The server SHALL summarise open invoices: totals per currency, how many are overdue, how many are
due within 7 days, and the next ones to pay.

#### Scenario: Overdue
- **WHEN** an open invoice's due date is in the past
- **THEN** the summary counts it as overdue and lists it first

### Requirement: Swiss QR-bill
The server SHALL parse Swiss QR-bill payloads, and SHALL decode them from images in the inbox.
Data from a decoded QR-bill SHALL take precedence over AI guesses, and the item SHALL be filed as
an invoice.

#### Scenario: Parse payload
- **WHEN** a valid SPC 0200 payload is parsed
- **THEN** the IBAN, creditor, amount, currency and reference are returned

#### Scenario: Photo of a QR-bill
- **WHEN** an inbox image contains a QR-bill
- **THEN** an invoice is created with the QR-bill's IBAN, amount and reference, linked to a
  document of kind `invoice`

### Requirement: Bills live in spaces
A bill SHALL belong to a space like any other item. A bill filed from a member's inbox SHALL go to
the space the member picks, else where their new items go (their own space unless they chose Family), and a bill in a personal or shared space SHALL be
counted only for the members who see it, in due lists, Today and the assistant.

#### Scenario: A private bill
- **WHEN** a member files their own phone bill to their personal space
- **THEN** other adults get 404 for it and it is not in their list of what is due
