## ADDED Requirements

### Requirement: Name a share link
A member SHALL be able to give their share link a name of at most 80 characters, when making it or later,
without changing its address. The system SHALL show the name wherever it lists the link to members, and
SHALL NOT show it to visitors.

#### Scenario: Tell two links apart
- **WHEN** a member makes two links to an album, "Grandparents" and "Friends"
- **THEN** the share window and Settings → Links list them under these names

#### Scenario: A visitor opens a named link
- **WHEN** a visitor opens the link "Grandparents"
- **THEN** they see the album's name, not the link's

#### Scenario: Take the name away
- **WHEN** a member empties the name of a link
- **THEN** the link is listed under the name of its item, at the same address
