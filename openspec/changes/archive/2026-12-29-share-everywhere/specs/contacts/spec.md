## ADDED Requirements

### Requirement: Share a contact or a default book in Homy
Sharing a contact SHALL move it to the default address book of the space of the people picked, made when
missing. A default address book SHALL be shareable like any other; the space it leaves SHALL get a new,
empty default book.

#### Scenario: Share the default book
- **WHEN** a member shares their default address book with Marc
- **THEN** Marc sees it with its contacts, and the member has a new, empty default book
