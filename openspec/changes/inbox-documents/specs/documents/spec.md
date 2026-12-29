## MODIFIED Requirements

### Requirement: Documents preferences
Each member SHALL have their own Documents preferences:
- their scan colour (else the household's)
- whether a scanned page's outline is looked for
- the list order without a search (document date, date added, title)
- whether the folder tree is shown

#### Scenario: Preferences are one member's
- **WHEN** a member sorts by title and hides the folder tree
- **THEN** other members' lists are unchanged

#### Scenario: Scanning without outline detection
- **WHEN** a member who turned page outline detection off adds a photo to a scan
- **THEN** the whole photo is the page, in the member's scan colour
