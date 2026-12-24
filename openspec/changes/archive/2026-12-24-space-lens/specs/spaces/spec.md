## MODIFIED Requirements

### Requirement: Space filter and moving items
Lists SHALL show the spaces the member's space lens shows, and SHALL accept a space filter: the
member's own space, the Family space, or one shared space, which lists that space even when the
lens hides it. A member who created a visible item, or who can edit the space it is in, SHALL be
able to move it to any space they can edit. Its file, the events of a calendar and the contacts of an
address book SHALL move with it.

#### Scenario: Sharing a private document
- **WHEN** a member moves their private document to the Family space
- **THEN** every member can open it

#### Scenario: Moving a calendar
- **WHEN** a member moves their calendar to a shared space
- **THEN** its events are visible to that space's members only

#### Scenario: Filter on a hidden space
- **WHEN** a member hides "Parents" and asks the calendar for "Parents" only
- **THEN** its events are listed

### Requirement: How apps show several spaces
Every app SHALL show what is in several spaces in one of three ways, per app or per section, with
no space selector of its own:
- **merged**: every item in the spaces the lens shows, in one view, each marked with its space, with
  a note when the lens hides some spaces;
- **scoped**: totals of one space at a time, the lens's focus space, named by a chip that opens the
  lens;
- **none**: data about people, with no space.

#### Scenario: Calendar is merged
- **WHEN** a member has Family events and events in "Parents" and hides "Parents"
- **THEN** the calendar shows only the Family events and says one space is hidden

#### Scenario: Budget is scoped
- **WHEN** a member makes "Parents" their focus space
- **THEN** the budget, the Money overview and net worth show "Parents" until they pick another space

## ADDED Requirements

### Requirement: Space lens
Each member SHALL have one space lens per household, kept on the server: the spaces they see that
are hidden from every list, and a focus space. A space they don't see SHALL be dropped from it;
hiding every space SHALL hide none; a hidden or gone focus SHALL be dropped. A space created or
joined later SHALL show. Lists, Today, the Inbox and the assistant's list tools SHALL leave hidden
spaces out, while an item in a hidden space SHALL still open by id. Scoped views given no space
SHALL show the focus space, else the member's default space. A new item given no space SHALL go to
the focus space when the member may add to it, else to their default space.

#### Scenario: Hidden space
- **WHEN** a member hides "Parents"
- **THEN** its shopping lists, events and bills leave their lists and Today, and a link to one of them still opens it

#### Scenario: New space shows
- **WHEN** a member who hides Family creates "Taxes"
- **THEN** what is in "Taxes" shows in their lists

#### Scenario: Focus drives the budget
- **WHEN** a member's focus is "Parents" and the budget is asked for with no space
- **THEN** it is the budget of "Parents"

#### Scenario: New items follow the focus
- **WHEN** a member's focus is "Parents" and they add an account without naming a space
- **THEN** the account is in "Parents"

#### Scenario: Assistant follows the lens
- **WHEN** a member hides "Parents" and asks the assistant for their bills
- **THEN** the bills in "Parents" are not listed
