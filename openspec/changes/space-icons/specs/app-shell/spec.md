## MODIFIED Requirements

### Requirement: Space selector in the shell
The sidebar, and the More sheet on a phone, SHALL show a space selector when the member sees more than one
space. Closed, it SHALL name the selected spaces, each with its icon except the member's own; when they don't fit it SHALL say how
many more there are, and its accessible name SHALL give them all. It SHALL open a menu with a checkbox per
space, Mine first and Family second, "Select all" and "New space…". The last selected space SHALL stay
selected. A child SHALL see only their spaces.

#### Scenario: Unselect a space
- **WHEN** a member with Mine and Family selected unchecks Family in the sidebar
- **THEN** the selector reads "Mine" and every app's lists leave Family out

#### Scenario: On a phone
- **WHEN** a member opens the More sheet on a phone
- **THEN** the space selector is there, with the names of the selected spaces
