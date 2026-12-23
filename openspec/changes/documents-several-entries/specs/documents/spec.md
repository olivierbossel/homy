## MODIFIED Requirements

### Requirement: Entries from documents
Once a document is read, it SHALL suggest the entries it could give in the apps that are on:
- an invoice with an amount: a bill (Money)
- a receipt with an amount: an expense on an account the member sees (Money)
- each regular payment a contract or policy sets, with an amount and interval: a subscription
  (Money), up to 5
- each appointment or deadline a document sets: an event (Calendar), up to 5

Each suggestion SHALL be pre-filled from the reading and editable. A member SHALL add it or
dismiss it. An added or dismissed suggestion SHALL NOT be suggested again for that document, and
the document's other suggestions SHALL stay. A bill or an expense SHALL NOT be suggested again
once one is linked. Dismissing a kind of entry without naming a suggestion SHALL dismiss every
suggestion of that kind.

An entry made from a document SHALL link to it. The document SHALL list its entries, and each can
be unlinked without deleting the entry. A member SHALL see the entries only of documents they can
see. Creating an entry in an app that is off SHALL answer 409.

#### Scenario: An invoice becomes a bill
- **WHEN** a member adds the bill an invoice suggests, with the amount changed
- **THEN** a bill with that amount is created in Money, linked to the document, and the suggestion is gone

#### Scenario: A receipt meets its bank transaction
- **WHEN** a receipt of CHF 54.20 dated 2 December is read and the account has an unlinked transaction of −54.20 on 3 December
- **THEN** the expense suggestion names that transaction, and adding it attaches the receipt to it instead of creating another

#### Scenario: A transaction takes one receipt
- **WHEN** a member attaches a second receipt to a transaction that already has one
- **THEN** the server answers 409

#### Scenario: An appointment
- **WHEN** a letter sets an appointment on 12 January 2027 at 14:30 and a member in Zurich adds it
- **THEN** an event at 13:30 UTC is created in Calendar, linked to the letter

#### Scenario: Two policies in one letter
- **WHEN** a letter covers a household contents policy and a liability policy, and a member adds the liability one
- **THEN** it becomes a subscription linked to the letter, and the household contents policy is still suggested

#### Scenario: App off
- **WHEN** Money is off
- **THEN** contracts suggest no subscription and creating one from a document answers 409
