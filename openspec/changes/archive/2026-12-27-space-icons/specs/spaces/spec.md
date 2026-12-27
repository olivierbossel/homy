## RENAMED Requirements

- FROM: `### Requirement: Color and icon of a space`
- TO: `### Requirement: Icon of a space`

## MODIFIED Requirements

### Requirement: Icon of a space
Every space SHALL have an icon from a fixed list, the same for everyone who sees it, and no color. Family SHALL start
with People; any other new space given none SHALL get the icon the fewest spaces of the household have. The editors of
a shared space, and the owner and admins for the Family space, SHALL be able to change it in Settings; a member SHALL
see no icon for their own space. A change by anyone else SHALL get 403. An export SHALL carry the icons and an import
SHALL give them back to the shared spaces it makes.

#### Scenario: Seen by everyone
- **WHEN** Mom gives "Parents" the icon heart
- **THEN** Dad sees "Parents" with the same icon in every app

#### Scenario: New spaces differ
- **WHEN** Mom creates two spaces without choosing an icon
- **THEN** each has its own icon, and neither has Family's

#### Scenario: Read-only member
- **WHEN** a member with the read role changes the icon of a shared space
- **THEN** the server answers 403, and Settings shows them no picker

#### Scenario: An admin and a member's own space
- **WHEN** an admin changes the icon of Family, then of another adult's own space
- **THEN** the first is saved, and the second is answered 404

#### Scenario: An older client
- **WHEN** a client renames a space without naming an icon, or sends a color
- **THEN** the space keeps its icon, and the color is ignored

### Requirement: Space mark
Every app that shows items of several spaces SHALL mark each item that is not in the member's own space by the icon of
its space after its title, with the space's name on hover or keyboard focus, whichever spaces are selected. Items in the
member's own space SHALL have no mark. An item's own view SHALL name its space unless it is the member's own. The accessible
name of every item SHALL give the space's name, Mine included. The mark, or the item's menu when the mark is inside a
button, SHALL open a card with the space, who sees it, a way to show only that space, and a way to move or share the
item for members who may.

#### Scenario: Whose photo is it
- **WHEN** a member looks at photos of Family, their own and "Parents"
- **THEN** those of Family and "Parents" have the icon of their space, their own have nothing, and a screen reader hears
  the space of each with the date

#### Scenario: Show only one space
- **WHEN** a member opens the mark of an item in "Parents" and picks "Show only this space"
- **THEN** every app shows only "Parents", still marked, until they select other spaces

#### Scenario: One color per event
- **WHEN** a member looks at events of Family and their own
- **THEN** each has its calendar's color, and only those of Family have an icon

### Requirement: How apps show the selected spaces
Every app SHALL show what is in the selected spaces in one of three ways, per app or per section, with
no space selector of its own:
- **merged**: every item in the selected spaces, in one view, each marked with its space unless it is the member's own;
- **summed**: totals that add up the selected spaces, with a mark for each other space a total comes from;
- **none**: data about people, with no space.

#### Scenario: Calendar is merged
- **WHEN** a member has Family events and events in "Parents" and unselects "Parents"
- **THEN** the calendar shows only the Family events

#### Scenario: Budget is summed
- **WHEN** a member selects Family and "Parents"
- **THEN** the budget, the Money overview and net worth add up both
