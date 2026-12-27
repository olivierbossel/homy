## MODIFIED Requirements

### Requirement: Space mark
Every app that shows items of several spaces SHALL mark each item, Mine included, by a dot in its
space's color, with the space's name on hover or keyboard focus. With one space selected, items SHALL have
no dot. Events and contacts SHALL have no dot: they
show the color of their calendar or address book, which is in one space. An item's own view SHALL name its space. The accessible name of every item SHALL give the space's
name. The mark, or the item's menu when the mark is inside a button, SHALL open a card with the space, who
sees it, a way to show only that space, and a way to move or share the item for members who may.

#### Scenario: Whose photo is it
- **WHEN** a member looks at photos of Family, their own and "Parents"
- **THEN** each has the dot of its space, and a screen reader hears the space of each with the date

#### Scenario: Show only one space
- **WHEN** a member opens the mark of an item in "Parents" and picks "Show only this space"
- **THEN** every app shows only "Parents", without dots, until they select other spaces

#### Scenario: One color per event
- **WHEN** a member looks at events of Family and their own
- **THEN** each has its calendar's color and no dot, and its menu still opens the card of its space
