## MODIFIED Requirements
### Requirement: Document passages
A document's text SHALL be cut into passages of about 1,000 characters, by page for PDFs, and each
passage SHALL be embedded when embeddings are available. When the model that searches documents
changes, the passages SHALL be embedded again with it in the background; until then those documents
SHALL be found by their words.

#### Scenario: Documents read before passages
- **WHEN** the server starts with documents that have no passages
- **THEN** their passages are built from the text already read, with no AI call

#### Scenario: Another model
- **WHEN** an admin has another model search documents, or the default one finishes downloading
- **THEN** the documents already there are embedded with it, without being read again

### Requirement: Suggested document details
When AI is configured, the server SHALL suggest a title, tags (preferring tags the household
already uses), a date and a kind for fields the user left empty, and keep what it found on the
document. Without AI, simple rules SHALL suggest a date and a kind from the document's text when they
can tell its kind; the title and tags stay as they are.

#### Scenario: Fields left empty
- **WHEN** a member uploads a document with only a title and AI reads it
- **THEN** the title stays, and a date, a kind and tags are suggested

### Requirement: Find documents
The document list SHALL filter by folder, tag and kind. With a query, it SHALL rank by full-text
and title similarity, merged with the passages' vector similarity when embeddings are available. With
a model on this server, only documents close enough to the search SHALL be found by meaning.
Each result SHALL carry the passage that matched best and its page, when the file has pages.

#### Scenario: Text search
- **WHEN** a member searches `bail`
- **THEN** documents whose title or content contains `bail` are returned first

#### Scenario: The passage that matched
- **WHEN** a member searches a word that only appears at the end of a long document
- **THEN** the result shows the passage with that word

#### Scenario: Another language
- **WHEN** a member searches `car` and a document only says `Skoda, première mise en circulation`
- **THEN** it is found

#### Scenario: About nothing here
- **WHEN** no document has the word searched, nor is about it
- **THEN** the search finds nothing

### Requirement: Documents file themselves
Once a document is read, the server SHALL put it in a folder from its kind. With the Standard
preset, each kind has a folder template, for example `Finance/Taxes/{year}`, `Health/{person}` or
`Contracts/{issuer}`, named in the household's folder language (English or French).
A document whose kind was only guessed by rules SHALL wait for a member to file it.

#### Scenario: A tax letter
- **WHEN** a tax document dated 2026 is read with the Standard preset in English
- **THEN** it is in `Finance/Taxes/2026`, those folders are created once and reused, and the sheet says "Filed in Finance/Taxes/2026"

#### Scenario: A guessed kind
- **WHEN** AI is off and rules take a document for an invoice
- **THEN** it says it is an invoice, and it is in no folder

### Requirement: Automatic entries
The household SHALL choose when documents make entries on their own:
- off
- exact (the default): bills from Swiss QR-bills
- confident: also anything read with confidence ≥ 0.9, and receipts that match a bank
  transaction

It SHALL also choose which kinds of entry are suggested at all. Only the owner and admins change
this. Appointments, and what rules read without AI, SHALL only be suggested. An automatic entry that fails SHALL stay a suggestion
and SHALL NOT fail the reading.

#### Scenario: A sure invoice
- **WHEN** the household chose "confident" and an invoice is read with confidence 0.95
- **THEN** its bill is created and linked without a member asking

#### Scenario: By default
- **WHEN** an invoice without a QR-bill is read with the default settings
- **THEN** its bill is only suggested

#### Scenario: Read by rules
- **WHEN** the household chose "confident", AI is off and rules find an invoice's amount and sender
- **THEN** its bill is only suggested
