## MODIFIED Requirements

### Requirement: Review and file
Members SHALL file an item as a document or as an invoice, with corrected metadata. They SHALL
also be able to dismiss, retry or delete an item. A filed item SHALL link to what it created.

#### Scenario: File as document
- **WHEN** a member files a review item with a title and tags
- **THEN** a document with that title, tags and the same stored file is created
- **AND** the item status is `filed`, with `filed_as` set to `document`

#### Scenario: File as invoice
- **WHEN** a member files a review item as an invoice with a payee, amount and due date
- **THEN** an invoice is created and linked to a new document of kind `invoice`
- **AND** the item has `filed_as` set to `invoice`

#### Scenario: Counts
- **WHEN** the inbox is listed
- **THEN** the response includes the number of items in each status
