## MODIFIED Requirements

### Requirement: Source document of an entry
The server SHALL give the document an entry (bill, transaction, subscription, event) comes from,
to members who can see that document. The Calendar event sheet, and Money's transaction, recurring
charge and bill sheets, SHALL link to it, and the link SHALL open that document.

#### Scenario: From the calendar back to the letter
- **WHEN** a member opens an event made from a letter
- **THEN** the event sheet shows "Source document" with the letter's title, and opening it shows the letter

#### Scenario: From Money back to the receipt
- **WHEN** a member opens a transaction a receipt was attached to
- **THEN** the transaction sheet shows "Source document" with the receipt's title, and opening it shows the receipt
