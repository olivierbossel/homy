## ADDED Requirements

### Requirement: Share in Homy everywhere
Every item of a space that has a Share… action SHALL be shareable in Homy: with everyone, with some
members, or with nobody. A member who can't change who sees it SHALL be shown who does. A contact, an
event, or a file SHALL be shareable without what it is in.

#### Scenario: One contact for one person
- **WHEN** a member shares a contact of theirs with Marc
- **THEN** Marc sees the contact, and the other members don't

#### Scenario: Someone else decides
- **WHEN** a member who doesn't manage Family calendars picks Share… on one
- **THEN** the window says who sees it and offers no change

### Requirement: Sharing has one place in menus
In the menu of any item or page, the actions about who sees it SHALL be together after the item's own
actions, starting with Share…, and only what deletes SHALL come after them.

#### Scenario: Two apps
- **WHEN** a member opens the menu of a contact, then the menu of a file
- **THEN** Share… is in the last part before the one that deletes, in both
