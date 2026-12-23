## ADDED Requirements

### Requirement: Entries from documents
Once a document is read, it SHALL suggest the entries it could give in the apps that are on:
- an invoice with an amount: a bill (Invoices)
- a receipt with an amount: an expense (Accounts)
- a contract or policy with a regular amount and interval: a subscription (Subscriptions)
- a document that sets an appointment or deadline: an event (Calendar)

Each suggestion SHALL be pre-filled from the reading and editable. A member SHALL add it or
dismiss it; a dismissed or linked kind SHALL NOT be suggested again for that document.

An entry made from a document SHALL link to it. The document SHALL list its entries, and each can
be unlinked without deleting the entry. A member SHALL see the entries only of documents they can
see. Creating an entry in an app that is off SHALL answer 409.

#### Scenario: An invoice becomes a bill
- **WHEN** a member adds the bill an invoice suggests, with the amount changed
- **THEN** a bill with that amount is created in Invoices, linked to the document, and the suggestion is gone

#### Scenario: A receipt meets its bank transaction
- **WHEN** a receipt of CHF 54.20 dated 2 December is read and the account has an unlinked transaction of −54.20 on 3 December
- **THEN** the expense suggestion names that transaction, and adding it attaches the receipt to it instead of creating another

#### Scenario: A transaction takes one receipt
- **WHEN** a member attaches a second receipt to a transaction that already has one
- **THEN** the server answers 409

#### Scenario: An appointment
- **WHEN** a letter sets an appointment on 12 January 2027 at 14:30 and a member in Zurich adds it
- **THEN** an event at 13:30 UTC is created in Calendar, linked to the letter

#### Scenario: App off
- **WHEN** Subscriptions is off
- **THEN** contracts suggest no subscription and creating one from a document answers 409

### Requirement: Automatic entries
The household SHALL choose when documents make entries on their own:
- off
- exact (the default): bills from Swiss QR-bills
- confident: also anything read with confidence ≥ 0.9, and receipts that match a bank
  transaction

It SHALL also choose which kinds of entry are suggested at all. Only the owner and admins change
this. Appointments SHALL only be suggested. An automatic entry that fails SHALL stay a suggestion
and SHALL NOT fail the reading.

#### Scenario: A sure invoice
- **WHEN** the household chose "confident" and an invoice is read with confidence 0.95
- **THEN** its bill is created and linked without a member asking

#### Scenario: By default
- **WHEN** an invoice without a QR-bill is read with the default settings
- **THEN** its bill is only suggested

### Requirement: Source document of an entry
The server SHALL give the document an entry (bill, transaction, subscription, event) comes from,
to members who can see that document. The Calendar event sheet SHALL link to it.

#### Scenario: From the calendar back to the letter
- **WHEN** a member opens an event made from a letter
- **THEN** the event sheet shows "Source document" with the letter's title, and opening it shows the letter
