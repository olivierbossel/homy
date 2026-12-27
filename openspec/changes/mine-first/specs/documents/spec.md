## ADDED Requirements

### Requirement: The space of a new document or folder
A document or folder added without naming a space SHALL go to the space of the folder it is added to,
when the member may add there, else where their new items go. An event made from a document SHALL be in
the document's space.

#### Scenario: Upload to a Family folder
- **WHEN** a member uploads a file into a folder of the Family space without naming a space
- **THEN** the document is in the Family space

#### Scenario: Upload with no folder
- **WHEN** a member with no preference uploads a file without naming a folder or a space
- **THEN** the document is in their own space
