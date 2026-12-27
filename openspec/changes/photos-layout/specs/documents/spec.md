## ADDED Requirements

### Requirement: Adding documents from a window
"Upload" SHALL open the same window as Photos, for any kind of file, and SHALL name the folder the files
also go into. The scanner SHALL let the member pick the space of the scan before saving it, starting from
where their new items go.

#### Scenario: Upload in a Family folder
- **WHEN** a member opens a Family folder, presses "Upload" and adds a file
- **THEN** the window starts on Family and names the folder, and the document is in that folder and space

#### Scenario: Scan for the family
- **WHEN** a member scans a page and picks Family before saving
- **THEN** the document is in the Family space
