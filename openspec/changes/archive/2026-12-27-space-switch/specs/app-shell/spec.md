## MODIFIED Requirements

### Requirement: Space selector in the shell
The sidebar, and the More sheet on a phone, SHALL show a space selector when the member sees more than one
space. Closed, it SHALL name the selected spaces, each with its icon except the member's own; when they don't fit it SHALL say how
many more there are, and its accessible name SHALL give them all. It SHALL open a menu with every space, the selected
ones checked, Mine first and Family second, "Select all" and "New space…". Picking a space SHALL switch to it: it
becomes the only one selected and the menu closes. With ⌘ or Ctrl held (click or Enter), or with a long press on a
touch screen, it SHALL be added to the selected spaces or taken out, and the menu SHALL stay open. The menu SHALL
explain both in one short text. The last selected space SHALL stay selected. A child SHALL see only their spaces.

#### Scenario: Switch to a space
- **WHEN** a member with Mine and Family selected clicks Family in the selector
- **THEN** the menu closes, the selector reads "Family" and every app shows only Family

#### Scenario: Unselect a space
- **WHEN** a member with Mine and Family selected clicks Family with ⌘ or Ctrl held
- **THEN** the menu stays open, the selector reads "Mine" and every app's lists leave Family out

#### Scenario: Add a space by touch
- **WHEN** a member with only Family selected presses and holds Mine on a phone
- **THEN** both are selected and the menu stays open

#### Scenario: On a phone
- **WHEN** a member opens the More sheet on a phone
- **THEN** the space selector is there, with the names of the selected spaces
