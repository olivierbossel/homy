## ADDED Requirements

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
