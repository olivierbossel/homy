## MODIFIED Requirements

### Requirement: Organise documents
Members SHALL edit a document's title, kind, date, notes, tags and folder. They SHALL manage a
folder tree, shown next to the list (in a sheet on phones), and move a document into a folder from
its menu or by dragging it onto the folder. Deleting a folder SHALL keep its documents by moving
them to the parent. Each document and folder SHALL open a context menu with its actions (right
click, or long press on touch screens). The same actions SHALL stay reachable without it.

#### Scenario: Delete a folder
- **WHEN** a folder that contains documents is deleted
- **THEN** its documents move to the parent folder

#### Scenario: Delete a document
- **WHEN** the last document that uses a blob is deleted
- **THEN** the blob is removed from storage

#### Scenario: Drag onto a folder
- **WHEN** a member drags a document onto a folder of the tree
- **THEN** the document moves into that folder

## ADDED Requirements

### Requirement: Documents file themselves
Once a document is read, the server SHALL put it in a folder from its kind:
- With the Standard preset, each kind has a folder template, for example `Finance/Taxes/{year}`,
  `Health/{person}` or `Contracts/{issuer}`, named in the household's folder language (English or
  French).
- `{year}` SHALL come from the document's date (else when it was added).
- `{person}` SHALL come from the household member the document is about (else the member who added
  it).
- `{issuer}` SHALL come from who issued it.
- A segment whose value is unknown SHALL be left out.

Folders SHALL be looked up by name in the document's space and created when missing, if the
household allows it. A document of kind `other` SHALL go only to an existing folder that the AI
names.

The server SHALL NOT file a document whose folder a member chose (at upload, in the document,
or by moving it). The document SHALL show the folder it was filed in, and Undo SHALL take it out
for good. Members SHALL be able to file every document that has no folder by the current rules.

#### Scenario: A tax letter
- **WHEN** a tax document dated 2026 is read with the Standard preset in English
- **THEN** it is in `Finance/Taxes/2026`, those folders are created once and reused, and the sheet says "Filed in Finance/Taxes/2026"

#### Scenario: Undo
- **WHEN** a member undoes the filing of a document
- **THEN** it has no folder, and filing it again later leaves it where it is

#### Scenario: A member's choice stays
- **WHEN** a document is uploaded into a folder
- **THEN** it stays in that folder after it is read

#### Scenario: Private documents
- **WHEN** a member's private document is filed
- **THEN** it goes into folders of that member's own space, which others don't see

#### Scenario: The person it is about
- **WHEN** the AI reads a medical document as being about the member Ana
- **THEN** it is filed in `Health/Ana`

### Requirement: Automatic tags
When a document is read, the server SHALL add, in order:
1. the issuer, unless the household turned that off;
2. the year, if the household turned that on;
3. the AI's tags.

Tags SHALL be normalised and capped at the household's maximum (1–10, default 5). Tags already on
the document SHALL stay. Tags a member set SHALL NOT be changed. When the household prefers
existing tags, the AI SHALL get its most used tags to choose from.

#### Scenario: Issuer tag
- **WHEN** the AI reads a document issued by Assura and tags it `health`
- **THEN** its tags are `assura` and `health`

#### Scenario: Member tags
- **WHEN** a document is uploaded with tags
- **THEN** reading it leaves its tags as they were

### Requirement: Duplicate warning
When the household warns about duplicates, an upload of a file that is identical to a document
the member can see SHALL still succeed. The response SHALL name that document.

#### Scenario: Same file twice
- **WHEN** a member uploads a file that is already in Documents
- **THEN** the app says so and offers to open the other document

### Requirement: Documents settings
The household SHALL have Documents settings that only the owner and admins change and every
member can read:
- filing preset (Standard, by year only, off)
- folder language
- creating missing folders
- a folder rule per kind: a path of up to 5 folders with `{year}`, `{person}` and `{issuer}`; an
  empty rule keeps the kind out of folders
- automatic tags (issuer, year, reuse existing tags, maximum)
- duplicate warning
- default scan colour

Each member SHALL have their own preferences:
- documents they send in a chat are filed when Homy is sure, or always wait in their Inbox
- their scan colour (else the household's)
- whether a scanned page's outline is looked for
- the list order without a search (document date, date added, title)
- whether the folder tree is shown

#### Scenario: A member can't change the household's settings
- **WHEN** a member who is not an admin changes the Documents settings
- **THEN** the server answers 403, and the app shows the settings read-only

#### Scenario: An invalid rule
- **WHEN** an admin saves a rule with an unknown placeholder or more than 5 folders
- **THEN** the change is refused

#### Scenario: Preferences are one member's
- **WHEN** a member sorts by title and hides the folder tree
- **THEN** other members' lists are unchanged

#### Scenario: Scanning without outline detection
- **WHEN** a member who turned page outline detection off adds a photo to a scan
- **THEN** the whole photo is the page, in the member's scan colour
