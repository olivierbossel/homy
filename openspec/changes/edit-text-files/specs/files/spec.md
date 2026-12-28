## ADDED Requirements

### Requirement: Edit text files
Members who can edit a space SHALL edit its text files up to 1 MB in the app: Markdown beside its preview
(one at a time on a phone), code with its colors and line numbers, plain text, and CSV or TSV files as a
table or as text. Edit SHALL be in Quick Look and in the file's menu. A save SHALL keep the file's line ends,
byte order mark and CSV separator. Files that aren't UTF-8 text SHALL NOT be edited. Closing the editor with
unsaved changes SHALL ask first. Files of imported storage folders SHALL only be saved as a copy.

#### Scenario: Change a note
- **WHEN** a member opens a Markdown file, presses Edit, writes a line and saves
- **THEN** the file has the new content, under the same name and in the same folder

#### Scenario: A table
- **WHEN** a member changes a cell of a CSV file separated by semicolons, and saves
- **THEN** the other cells are unchanged, and the separator is still a semicolon

#### Scenario: Closing by mistake
- **WHEN** a member closes the editor with changes that aren't saved
- **THEN** the app asks whether to keep editing or to close without saving

#### Scenario: A member who only reads the space
- **WHEN** a member opens a file of a space they only read
- **THEN** the file is shown without Edit, and the server refuses a change

### Requirement: New text files
Where a member may add files, Files SHALL offer a new Markdown note and a new text file. Nothing SHALL be
stored before the first save.

#### Scenario: Write a note
- **WHEN** a member picks New Markdown note, names it "groceries", writes and saves
- **THEN** `groceries.md` is in the folder on screen

### Requirement: File versions
Each change of a file's content SHALL keep the content before it as a version. The original SHALL be kept as
long as the file, and the 20 latest versions for 90 days. Members who can edit the space SHALL see the
versions, what they held, when and by whom they were saved, and bring one back, which is a change like
another. Versions SHALL follow the file when it moves or comes back from the Trash, go with it when it is
deleted for good, and count in the storage used.

#### Scenario: Bring the original back
- **WHEN** a member opens the versions of a note changed three times and restores the original
- **THEN** the note has its first content again, and the last content is among its versions

#### Scenario: Save from a computer
- **WHEN** a text editor saves the same file over WebDAV every minute
- **THEN** these saves make one version, not one each

### Requirement: Changes at the same time
A save SHALL name the content it started from. When the file has changed since, the server SHALL refuse with
the code `changed`, and the app SHALL offer to save as a copy or to load the other version.

#### Scenario: Two editors
- **WHEN** two members edit the same list, and the second one saves after the first
- **THEN** the first one's save is kept, and the second one is offered to save a copy

### Requirement: Previews of pages
Markdown and HTML files SHALL be previewed as pages, without running scripts or loading anything from the
internet. HTML inside Markdown SHALL stay text.

#### Scenario: A page with a script
- **WHEN** a member opens an HTML file that holds a script and a picture of another site
- **THEN** its text is shown, the script doesn't run, and the picture isn't requested
