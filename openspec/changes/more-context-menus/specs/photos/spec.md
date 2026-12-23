## ADDED Requirements

### Requirement: People and duplicates have context menus
A person in Photos → People and each copy in Photos → Duplicates SHALL open a context menu by right
click or long press, with the actions the member can take on it.

#### Scenario: Name and hide a person from the menu
- **WHEN** a member who manages people right-clicks a person and picks "Name this person", then
  "Hide from People"
- **THEN** the person is named, then hidden from People

#### Scenario: Keep one copy
- **WHEN** the owner right-clicks a copy in a duplicate group and picks "Keep only this one"
- **THEN** the other copies are deleted and that copy stays
