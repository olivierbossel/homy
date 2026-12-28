## MODIFIED Requirements

### Requirement: Add menu in Files
The Files page SHALL offer an Add menu to upload files, upload a folder and make a new folder, only
where the member may add. At the top, where the spaces are listed, new things SHALL go to the space new
items go to everywhere (Mine unless the member chose another), and it SHALL open with them selected.
When a single space is selected, Files SHALL open in it instead of listing it.

#### Scenario: A space a member only reads
- **WHEN** a member opens a folder of a space they only read
- **THEN** the page has no Add button

#### Scenario: Add from the top
- **WHEN** a member with Mine and Family selected makes a folder at the top of Files
- **THEN** it is made in Mine, which opens with the folder selected

#### Scenario: One space selected
- **WHEN** a member with only Family selected opens Files
- **THEN** the files of Family are listed, and Add puts new things there
