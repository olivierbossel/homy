## MODIFIED Requirements

### Requirement: Find documents
The document list SHALL filter by folder, tags and kind. With several tags, only documents that have all of
them SHALL be listed. With a query, it SHALL rank by full-text and title similarity, merged with the passages'
vector similarity when embeddings are available. With a model on this server, only documents close enough to
the search SHALL be found by meaning. Each result SHALL carry the passage that matched best and its page, when
the file has pages.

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

#### Scenario: Two tags
- **WHEN** a member filters by `health` and `2026`
- **THEN** only documents with both tags are listed

## ADDED Requirements

### Requirement: Choose tags
A document's tags SHALL be edited in a field that shows each tag with a way to remove it, proposes the tags the
member already sees as they type, and makes a new one. The tags filter SHALL list every tag with a search, take
several, and be cleared in one click. The search and the filters SHALL be on one row, except on phones, where the
search is above the filters. All of it SHALL work with the keyboard.

#### Scenario: Reuse a tag
- **WHEN** a member types `impo` in a document's tags, and another document has the tag `impôts`
- **THEN** `impôts` is proposed, and choosing it adds it

#### Scenario: Clear the filter
- **WHEN** a member clicks the cross of the tags filter
- **THEN** all the documents of the folder are listed again

### Requirement: Document information
A click on a document of the list SHALL show its information (type, date, folder, space, tags, file, size, date
added, notes) beside the list, or in a drawer where there is no room, with a button that opens the document. A
double click SHALL open the document at once. With the keyboard, Space SHALL show the information and Enter
SHALL open the document.

#### Scenario: One click
- **WHEN** a member clicks a document
- **THEN** its information is shown, and the document isn't opened

#### Scenario: Two clicks
- **WHEN** a member double-clicks a document
- **THEN** it opens in its window

#### Scenario: Open file
- **WHEN** a member clicks Open file in the information
- **THEN** the document opens in its window
