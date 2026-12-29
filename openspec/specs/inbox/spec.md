# inbox Specification

## Purpose
Gives each member one place to drop files, from the app, a chat or an email, where Homy reads them
and files them in the right app or waits for a review.

## Requirements

### Requirement: Receive files into the inbox
Members and API tokens SHALL be able to send files to the inbox. Each file SHALL become an inbox
item in status `processing`, with a processing job queued for it.

#### Scenario: Agent sends a photo
- **WHEN** an API token uploads `facture.jpg` with source `agent`
- **THEN** an inbox item with source `agent` and status `processing` is created

### Requirement: Read and classify incoming files
Processing SHALL use the household's reader. When AI is configured, it SHALL extract a
classification, the issuer, the household members it is about, metadata, the text and any amounts
due. A Swiss QR-bill SHALL give exact payment data with or without AI. When AI is off and there is
no QR-bill, simple rules SHALL suggest what they find in the text, marked as read without AI, and the
item SHALL go to `review` whatever the household lets Homy file. When they can't tell what it is, it
SHALL go there without suggestions.

#### Scenario: AI off
- **WHEN** a photo without text is processed and AI is off
- **THEN** its status becomes `review` and it has no extraction

#### Scenario: A bill without AI
- **WHEN** AI is off and an electricity bill's text says `Total à payer CHF 1'243.15` and `Payable jusqu'au 02.01.2027`
- **THEN** the item waits in `review` as an invoice with that amount and due date, and says to check it

#### Scenario: Text read locally
- **WHEN** `document_text` uses a local OCR model and a photo with enough text arrives
- **THEN** only its text is sent to the AI to classify it

### Requirement: Filing what Homy is sure of
A confident Inbox item SHALL be filed automatically only when its member lets Homy file what they
send. A member who chose to review everything SHALL find every item in their Inbox.

#### Scenario: Confident non-money document
- **WHEN** the extraction has confidence ≥ 0.9, its kind is not invoice or receipt, and its member lets Homy file
- **THEN** the item is filed as a document automatically

#### Scenario: A member who reviews everything
- **WHEN** a confident contract arrives from a member who chose to review everything
- **THEN** the item waits in their Inbox with status `review`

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

### Requirement: Personal inbox
Inbox items SHALL belong to the member who sent them. Filing an item as a document SHALL save it to
the space the member picks, else where the sender's new items go (their own space unless they chose
Family); filing it as a bill SHALL follow the same rule. An item with no known sender SHALL go to
Family.

#### Scenario: Filing to my space
- **WHEN** a member files an inbox item as a document to their own space
- **THEN** the document and its file are in their space and other adults cannot open them

#### Scenario: A bill filed by itself
- **WHEN** a member with no preference sends a bill and it is filed without a space
- **THEN** the bill and its document are in their own space

### Requirement: Photos from the inbox
The reader SHALL classify a personal photograph as kind `photo`. When Photos is on, a JPEG, PNG or
WebP read as a photo with at least the auto-file confidence SHALL be filed to Photos in the sender's
default space; review SHALL offer filing any such image to Photos in a chosen space. Other files
SHALL be refused as photos.

#### Scenario: A photo sent from Telegram
- **WHEN** a member sends a beach photo to the household bot and the reader is confident it is a photo
- **THEN** it is filed to Photos and the chat reply says it was saved to Homy's photos

### Requirement: Photos of paperwork are scanned
When the Documents app is on, an image item that is paperwork SHALL be turned into a scanned PDF
before it is filed, if the page's outline is found in it. An item is paperwork when the reader
classifies it as anything but a photo or, without AI, when enough text was read from it. The PDF
SHALL replace the photo, which is no longer kept. Photos and images without a page outline SHALL
stay as they were sent.

#### Scenario: A contract photographed in a chat
- **WHEN** a member sends a photo of a contract to the assistant on Telegram and the AI reads it as a contract
- **THEN** the item becomes `{name}.pdf`, a straightened scan of the page, and is filed as a PDF document

#### Scenario: A holiday photo
- **WHEN** the reader classifies an incoming image as a photo
- **THEN** the image stays as it was sent

### Requirement: Files from email
Attachments of messages picked up from a member's email address SHALL become inbox items with
source `email`, owned by that member, with a note naming the sender and subject, and SHALL be read
and filed like any other inbox item.

#### Scenario: A bill by email
- **WHEN** a monitored message with `facture.pdf` arrives
- **THEN** an inbox item `facture.pdf` with source `email` is processed in the member's inbox

### Requirement: Tags of an item to review
Before filing an item, members SHALL choose its tags as in a document: from the tags they already see, or new ones.

#### Scenario: A suggested tag and a known one
- **WHEN** a member adds a tag of another document to an item under review and files it
- **THEN** the document has the suggested tags and that one
