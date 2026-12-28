## ADDED Requirements

### Requirement: Edit documents
Text, Markdown, code and CSV documents SHALL be edited as in Files, from the document and its menu, by members
who can edit their space. A saved document SHALL be read again so that searches find its new text. Its versions
SHALL work as in Files. Documents SHALL also offer a new Markdown note and a new text file, in the folder on
screen. A scan edited in the app SHALL NOT be built again with its text layer.

#### Scenario: Search for what was added
- **WHEN** a member adds a word to a Markdown document and saves
- **THEN** searching for this word finds the document

## MODIFIED Requirements

### Requirement: Download and preview
Members who can see a document SHALL download its file with its type and name, also when they only read its
space. The server SHALL send it inline by default, so the app can preview it, and files that could run in a
browser (HTML, SVG, XML) SHALL be sent so that they can't.

#### Scenario: Download
- **WHEN** a member requests the file of a document
- **THEN** its bytes are returned with the stored MIME type

#### Scenario: A member who only reads
- **WHEN** a member with the read role in a space opens one of its documents
- **THEN** its file is shown
