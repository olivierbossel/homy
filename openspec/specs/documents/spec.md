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
The server SHALL extract searchable text from PDFs and text files. When AI is configured, it
SHALL also transcribe images and suggest a title, tags and a date for fields the user left
empty.

#### Scenario: PDF text
- **WHEN** a PDF with a text layer is indexed
- **THEN** its text is stored and the document becomes `indexed`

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
and title similarity, merged with vector similarity when embeddings are available.

#### Scenario: Text search
- **WHEN** a member searches `bail`
- **THEN** documents whose title or content contains `bail` are returned first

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
