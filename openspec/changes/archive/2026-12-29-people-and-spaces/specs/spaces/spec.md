## MODIFIED Requirements

### Requirement: Share in Homy everywhere
Every item of a space that has a Share… action SHALL be shareable in Homy: with nobody, with some
members, or with the members of some spaces, Family among them. For several spaces the item SHALL go in the one
space of everyone in them. A member who can't change who sees it SHALL be shown who does. A contact, an
event, or a file SHALL be shareable without what it is in.

#### Scenario: One contact for one person
- **WHEN** a member shares a contact of theirs with Marc
- **THEN** Marc sees the contact, and the other members don't

#### Scenario: Someone else decides
- **WHEN** a member who doesn't manage Family calendars picks Share… on one
- **THEN** the window says who sees it and offers no change

#### Scenario: One space
- **WHEN** a member shares a list with the space "Parents"
- **THEN** the list is in "Parents", and whoever joins it later sees the list

#### Scenario: Several spaces
- **WHEN** a member shares a list with "Parents" and "Garden"
- **THEN** everyone in one of them sees the list, and nobody else
