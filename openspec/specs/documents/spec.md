# documents Specification

## Purpose
TBD - created by archiving change storage-documents. Update Purpose after archive.

## Requirements

### Requirement: Upload and store documents
Members SHALL upload a file with an optional title, folder and tags. Each document SHALL belong
to one household, and other households SHALL NOT be able to read it.

#### Scenario: Upload a PDF
- **WHEN** a member uploads `lease.pdf`
- **THEN** a document titled `lease` is created with status `pending`
- **AND** an index job is enqueued

#### Scenario: Other household
- **WHEN** a user of another household requests that document or its file
- **THEN** the response is 404

#### Scenario: Same file twice
- **WHEN** the same bytes are uploaded twice in one household
- **THEN** two documents exist and they share one stored blob

### Requirement: Index document content
The server SHALL read every document with the household's reader. It SHALL use the text layer of
PDFs and text files. For images and scanned PDFs, it SHALL read the text with the local OCR model
when the household chose one for `document_text`, otherwise with the chosen provider. When AI is
configured, it SHALL suggest a title, tags (preferring tags the household already uses), a date and
a kind for fields the user left empty, and keep what it found on the document. The text SHALL be
cut into passages of about 1,000 characters, by page for PDFs, and each passage SHALL be embedded
when embeddings are available.

#### Scenario: PDF text
- **WHEN** a PDF with a text layer is indexed
- **THEN** its text is stored and the document becomes `indexed`

#### Scenario: A photo read on the server
- **WHEN** a member uploads a photo of an invoice, AI is off and `document_text` uses a local OCR model
- **THEN** the invoice's text is stored and a search for a word in it finds the document

#### Scenario: Documents read before passages
- **WHEN** the server starts with documents that have no passages
- **THEN** their passages are built from the text already read, with no AI call

### Requirement: Organise documents
Members SHALL edit a document's title, kind, date, notes, tags and folder. They SHALL manage a
folder tree. Deleting a folder SHALL keep its documents by moving them to the parent.

#### Scenario: Delete a folder
- **WHEN** a folder that contains documents is deleted
- **THEN** its documents move to the parent folder

#### Scenario: Delete a document
- **WHEN** the last document that uses a blob is deleted
- **THEN** the blob is removed from storage

### Requirement: Find documents
The document list SHALL filter by folder, tag and kind. With a query, it SHALL rank by full-text
and title similarity, merged with the passages' vector similarity when embeddings are available.
Each result SHALL carry the passage that matched best and its page, when the file has pages.

#### Scenario: Text search
- **WHEN** a member searches `bail`
- **THEN** documents whose title or content contains `bail` are returned first

#### Scenario: The passage that matched
- **WHEN** a member searches a word that only appears at the end of a long document
- **THEN** the result shows the passage with that word

### Requirement: Download and preview
Members SHALL download the original file with its type and name. The server SHALL send it inline
by default, so the app can preview it.

#### Scenario: Download
- **WHEN** a member requests the file of a document
- **THEN** the original bytes are returned with the stored MIME type

### Requirement: Documents by space
Uploads and new folders SHALL take a space; a subfolder SHALL follow its parent. Search, tags,
folders and the contact activity SHALL include only documents the member can see.

#### Scenario: Search stays private
- **WHEN** an adult searches for words that only appear in another adult's private document
- **THEN** the document is not in the results

### Requirement: Manage tags
Members SHALL rename a tag on every document they can see. Renaming a tag to the name of another
tag SHALL merge them, keeping each document's other tags. Members SHALL also remove a tag from
every document they can see, and the documents SHALL stay.

#### Scenario: Merge two tags
- **WHEN** a member renames `impots` to `impôts`, which another document already has
- **THEN** every document has `impôts` once and `impots` is gone

### Requirement: Scan documents
Members SHALL scan paper documents from Documents: each photo added to a scan becomes a page. The
server SHALL look for the page's outline in each photo and use the whole photo when none is found.
Members SHALL be able to move a page's four corners, turn it by quarter turns, choose its colour
mode (auto, colour, greyscale, black & white, original), reorder and remove pages. Saving SHALL
make one PDF document of the pages, in order. Each page SHALL be straightened along its corners
with its true proportions, with even lighting and white paper. The document SHALL then be read and
indexed like an uploaded file.

#### Scenario: A photographed page is straightened
- **WHEN** a member adds a photo of an invoice lying at an angle on a table
- **THEN** the page's corners are found and the finished page shows only the invoice, upright, on white paper

#### Scenario: Several pages make one PDF
- **WHEN** a member adds two photos, turns the second page, moves it first and saves
- **THEN** one PDF document with two pages is created, the turned page first

#### Scenario: No outline
- **WHEN** a photo has no page outline
- **THEN** the whole photo is the page and the member is told so

#### Scenario: Corners must outline a page
- **WHEN** a member sends corners that cross or leave the photo
- **THEN** the change is refused

#### Scenario: A scanned page is searchable
- **WHEN** a scanned PDF is saved and `document_text` uses local OCR
- **THEN** its text is read and a search for a word in it finds the document

### Requirement: Scans are private and temporary
A scan SHALL be visible only to the member who started it, until it is saved or thrown away. A scan
SHALL expire a day after its last change, and its photos SHALL then be deleted. With the Documents
app off, scanning SHALL answer 404.

#### Scenario: Another member
- **WHEN** another member of the household asks for a member's scan or its pages
- **THEN** the server answers 404

#### Scenario: An abandoned scan
- **WHEN** a scan hasn't changed for a day
- **THEN** it and its photos are deleted

#### Scenario: Closing with pages
- **WHEN** a member closes the scanner with pages taken
- **THEN** the app asks before throwing them away
