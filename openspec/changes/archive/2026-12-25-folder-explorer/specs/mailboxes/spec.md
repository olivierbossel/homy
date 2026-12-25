## ADDED Requirements

### Requirement: Pick the mail folder
A member SHALL be able to pick the folder an address reads among the folders its mail server lists,
shown as a tree with readable names. Folders that hold no mail themselves SHALL only be opened.
Only the address's member SHALL list its folders.

#### Scenario: An accented folder
- **WHEN** the member picks `Maison/Reçus`
- **THEN** the address reads that folder from the next check

#### Scenario: Someone else's address
- **WHEN** another member asks for the address's folders
- **THEN** the API answers 404
