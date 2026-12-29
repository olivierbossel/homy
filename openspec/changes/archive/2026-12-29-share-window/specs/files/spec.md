## MODIFIED Requirements

### Requirement: Name a share link
A member SHALL be able to give their share link a name of at most 100 characters, when making it or
later, without changing its address. The system SHALL show the name in place of the item's wherever it
lists the link to members and to visitors who opened it, and SHALL NOT say it while the link asks for
its password. Names given while they were private SHALL stay unseen by visitors.

#### Scenario: Tell two links apart
- **WHEN** a member makes two links to an album, "Grandparents" and "Friends"
- **THEN** the share window and Settings → Links list them under these names

#### Scenario: A visitor opens a named link
- **WHEN** a visitor opens the link "Plans for the builder" to a folder
- **THEN** they see that name at the top

#### Scenario: Take the name away
- **WHEN** a member empties the name of a link
- **THEN** the link is listed and opened under the name of its item, at the same address

## ADDED Requirements

### Requirement: Changes through a share link
A link to a file, a document or a folder MAY let visitors change its files. This SHALL be off unless
the member turns it on, SHALL never allow more than what the member who made the link may do, and
SHALL be checked on every request. A visitor SHALL be able to edit a file, and in a folder add, rename
and delete files. The earlier content SHALL be kept as a version, and a deleted file SHALL go to the
Trash.

#### Scenario: Edit a text
- **WHEN** a visitor of a link that allows changes edits a file and saves it
- **THEN** the household sees the new content, and the earlier one among its versions

#### Scenario: Changed meanwhile
- **WHEN** someone else saved the file since the visitor opened it
- **THEN** the visitor's save is refused, and they are told

#### Scenario: A link that only shows
- **WHEN** a link doesn't allow changes
- **THEN** visitors are offered none, and the server refuses them

#### Scenario: The member may no longer edit
- **WHEN** the member who made the link loses the right to edit the item
- **THEN** visitors only see it
