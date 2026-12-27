## MODIFIED Requirements

### Requirement: Space mark
While several spaces are selected, every app SHALL mark each item that is not in the member's own space by the icon of
its space after its title, with the space's name on hover or keyboard focus, and an item's own view SHALL name that space.
Items in the member's own space SHALL have no mark. While one space is selected, whichever it is, no app SHALL show any
space's icon on its items, folders or headings. The accessible
name of every item SHALL give the space's name, Mine included. The mark, or the item's menu when the mark is inside a
button, SHALL open a card with the space, who sees it, a way to show only that space, and a way to move or share the
item for members who may.

#### Scenario: Whose photo is it
- **WHEN** a member looks at photos of Family, their own and "Parents"
- **THEN** those of Family and "Parents" have the icon of their space, their own have nothing, and a screen reader hears
  the space of each with the date

#### Scenario: Show only one space
- **WHEN** a member opens the mark of an item in "Parents" and picks "Show only this space"
- **THEN** every app shows only "Parents", without any mark, until they select other spaces

#### Scenario: One space selected
- **WHEN** a member switches from Mine and Family to Family alone
- **THEN** the icons go from every app, a screen reader still hears "Family", and they are back with both selected

#### Scenario: One color per event
- **WHEN** a member with Mine and Family selected looks at events of both
- **THEN** each has its calendar's color, and only those of Family have an icon

### Requirement: How apps show the selected spaces
Every app SHALL show what is in the selected spaces in one of three ways, per app or per section, with
no space selector of its own:
- **merged**: every item in the selected spaces, in one view, marked with their space (see Space mark);
- **summed**: totals that add up the selected spaces, marked with the other spaces a total comes from;
- **none**: data about people, with no space.

#### Scenario: Calendar is merged
- **WHEN** a member has Family events and events in "Parents" and unselects "Parents"
- **THEN** the calendar shows only the Family events

#### Scenario: Budget is summed
- **WHEN** a member selects Family and "Parents"
- **THEN** the budget, the Money overview and net worth add up both
