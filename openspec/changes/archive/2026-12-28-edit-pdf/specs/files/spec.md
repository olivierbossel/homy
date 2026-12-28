## ADDED Requirements

### Requirement: Edit PDFs
Members who can edit a space SHALL edit its PDFs in the app. They SHALL put pages in order, turn and delete
them, add pages from PDFs and JPEG or PNG pictures, and save some pages as a new PDF. They SHALL fill in form
fields and put on a page a signature, text, a date, ticks, crosses, highlights and drawings, and move, resize,
remove and undo them before saving. All but free drawing SHALL work with the keyboard alone. A save SHALL keep
the version before it.

#### Scenario: Sign a contract
- **WHEN** a member opens a contract, fills in its fields, signs on the pad and saves
- **THEN** the file holds the filled fields and the signature, and the unsigned contract is among its versions

#### Scenario: Put a scan in order
- **WHEN** a member moves the last page first, turns it and saves
- **THEN** the file has that page first and turned

#### Scenario: Other alphabets
- **WHEN** a member writes a text in Cyrillic
- **THEN** the saved page shows it as typed

### Requirement: Deleted pages leave the file
When a member deletes pages of a PDF or saves some pages as a new one, the file SHALL hold nothing of the other
pages: no text, picture, field value or chapter.

#### Scenario: Share a payslip without its second page
- **WHEN** a member deletes the second page and saves
- **THEN** the text and the pictures of that page aren't in the file any more

### Requirement: Kept signatures
A member SHALL be able to keep up to 5 signatures and delete them. Nobody else SHALL see them, the household's
owner and its admins included. They SHALL be sealed in the database, left out of exports, and deleted when the
member leaves. The app SHALL say that they are drawings, not certified electronic signatures.

#### Scenario: Sign again
- **WHEN** a member who kept a signature signs another PDF
- **THEN** the signature is offered, on every device of that member

### Requirement: PDFs that must not change
A protected PDF SHALL be shown as read-only. When a PDF holds a certified signature, saving SHALL first say that
the change breaks it, and offer a copy.

#### Scenario: A certified contract
- **WHEN** a member writes on a PDF signed with a certificate and saves
- **THEN** the app offers to save a copy, which leaves the signed file as it is
