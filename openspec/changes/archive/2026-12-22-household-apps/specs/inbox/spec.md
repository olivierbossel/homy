## ADDED Requirements

### Requirement: Filing follows enabled apps
The inbox SHALL file bills and receipts into Invoices when it is on, otherwise as a document when
Documents is on, otherwise keep the item for review with nowhere to file it.

#### Scenario: Scan a bill with Invoices off
- **WHEN** Invoices is off, Documents is on, and a bill photo is filed
- **THEN** it becomes a document and no bill is created
