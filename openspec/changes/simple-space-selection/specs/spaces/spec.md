## ADDED Requirements

### Requirement: Selected spaces
Each member SHALL have one selection of spaces per household, kept on the server and used by every app. It
SHALL be Mine and Family until they change it. A space the member creates SHALL be selected; a space
someone adds them to SHALL NOT be until they select it. A space they no longer see SHALL be dropped from
it, and with none left the selection SHALL be Mine and Family again.

#### Scenario: Added to a space
- **WHEN** Mom adds Dad to "Parents"
- **THEN** "Parents" is not selected for Dad, and its items show in his lists once he selects it

#### Scenario: Created
- **WHEN** a member creates "Taxes"
- **THEN** "Taxes" is selected for them

### Requirement: What the selection shows
Lists, Today, the Inbox and the assistant's list tools SHALL show only what is in the selected spaces,
while an item in another space the member sees SHALL still open by id.

#### Scenario: Not selected
- **WHEN** a member unselects "Parents"
- **THEN** its shopping lists, events and bills leave their lists and Today, and a link to one of them still opens it

#### Scenario: Assistant follows the selection
- **WHEN** a member unselects "Parents" and asks the assistant for their bills
- **THEN** the bills in "Parents" are not listed

### Requirement: How apps show the selected spaces
Every app SHALL show what is in the selected spaces in one of three ways, per app or per section, with
no space selector of its own:
- **merged**: every item in the selected spaces, in one view, each marked with its space;
- **summed**: totals that add up the selected spaces, with a mark for each space a total comes from;
- **none**: data about people, with no space.

#### Scenario: Calendar is merged
- **WHEN** a member has Family events and events in "Parents" and unselects "Parents"
- **THEN** the calendar shows only the Family events

#### Scenario: Budget is summed
- **WHEN** a member selects Family and "Parents"
- **THEN** the budget, the Money overview and net worth add up both

## MODIFIED Requirements

### Requirement: Space filter and moving items
Lists SHALL show the member's selected spaces, and SHALL accept a space filter: the
member's own space, the Family space, or one shared space, which lists that space even when it
is not selected. A member who created a visible item, or who can edit the space it is in, SHALL be
able to move it to any space they can edit. Its file, the events of a calendar and the contacts of an
address book SHALL move with it.

#### Scenario: Sharing a private document
- **WHEN** a member moves their private document to the Family space
- **THEN** every member can open it

#### Scenario: Moving a calendar
- **WHEN** a member moves their calendar to a shared space
- **THEN** its events are visible to that space's members only

#### Scenario: Filter on a hidden space
- **WHEN** a member unselects "Parents" and asks the calendar for "Parents" only
- **THEN** its events are listed

### Requirement: Space mark
Every app that shows items of several spaces SHALL mark each item, Mine included, by a dot in its
space's color, with the space's name on hover or keyboard focus. With one space selected, items SHALL have
no dot. An item's own view SHALL name its space. The accessible name of every item SHALL give the space's
name. The mark, or the item's menu when the mark is inside a button, SHALL open a card with the space, who
sees it, a way to show only that space, and a way to move or share the item for members who may.

#### Scenario: Whose photo is it
- **WHEN** a member looks at photos of Family, their own and "Parents"
- **THEN** each has the dot of its space, and a screen reader hears the space of each with the date

#### Scenario: Show only one space
- **WHEN** a member opens the mark of an item in "Parents" and picks "Show only this space"
- **THEN** every app shows only "Parents", without dots, until they select other spaces

## REMOVED Requirements

### Requirement: Space lens
**Reason**: Replaced by "Selected spaces", which names what is shown instead of what is hidden.
**Migration**: Saved choices are cleared; everyone starts with Mine and Family.

### Requirement: What the space lens hides
**Reason**: Replaced by "What the selection shows".
**Migration**: None.

### Requirement: The focus space
**Reason**: Members did not understand that it changed their totals and where new items went.
**Migration**: Totals add up the selected spaces; new items follow "Mine is the normal space".

### Requirement: How apps show several spaces
**Reason**: Replaced by "How apps show the selected spaces": totals add up instead of showing one space.
**Migration**: None.
