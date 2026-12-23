## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: Manage tags
Members SHALL rename a tag on every document they can see. Renaming a tag to the name of another
tag SHALL merge them, keeping each document's other tags. Members SHALL also remove a tag from
every document they can see, and the documents SHALL stay.

#### Scenario: Merge two tags
- **WHEN** a member renames `impots` to `impôts`, which another document already has
- **THEN** every document has `impôts` once and `impots` is gone
