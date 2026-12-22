# inbox Specification

## Purpose
TBD - created by archiving change inbox-scan. Update Purpose after archive.

## Requirements

### Requirement: Receive files into the inbox
Members and API tokens SHALL be able to send files to the inbox. Each file SHALL become an inbox
item in status `processing`, with a processing job queued for it.

#### Scenario: Agent sends a photo
- **WHEN** an API token uploads `facture.jpg` with source `agent`
- **THEN** an inbox item with source `agent` and status `processing` is created

### Requirement: Read and classify incoming files
When AI is configured, processing SHALL extract a classification, metadata, the text and any
amounts due. When AI is off, the item SHALL go to `review` without suggestions.

#### Scenario: AI off
- **WHEN** an item is processed and AI is off
- **THEN** its status becomes `review` and it has no extraction

#### Scenario: Confident non-money document
- **WHEN** the extraction has confidence ≥ 0.9 and its kind is not invoice or receipt
- **THEN** the item is filed as a document automatically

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

### Requirement: Filing follows enabled apps
The inbox SHALL file bills and receipts into Invoices when it is on, otherwise as a document when
Documents is on, otherwise keep the item for review with nowhere to file it.

#### Scenario: Scan a bill with Invoices off
- **WHEN** Invoices is off, Documents is on, and a bill photo is filed
- **THEN** it becomes a document and no bill is created
