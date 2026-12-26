## ADDED Requirements

### Requirement: Color and icon of a space
Every space SHALL have a color and an icon from fixed lists, the same for everyone who sees it. A new
space given none SHALL get the color the fewest spaces of the household have, and the icon of its
kind. The editors of a shared space, a member for their own space, and the owner and admins for the
Family space SHALL be able to change them; anyone else SHALL get 403. An export SHALL carry them and
an import SHALL give them back to the shared spaces it makes.

#### Scenario: Seen by everyone
- **WHEN** Mom gives "Parents" the color green and the icon heart
- **THEN** Dad sees "Parents" with the same color and icon in every app

#### Scenario: Read-only member
- **WHEN** a member with the read role changes the color of a shared space
- **THEN** the server answers 403, and Settings shows them no picker

#### Scenario: An admin and a member's own space
- **WHEN** an admin changes the icon of Family, then of another adult's own space
- **THEN** the first is saved, and the second is answered 404

#### Scenario: An older client
- **WHEN** a client renames a space without naming a color or icon
- **THEN** the space keeps both

### Requirement: Space mark
Every app that shows items of several spaces SHALL mark each item with its space, Family included,
by a badge in the space's color with its icon. The mark's accessible name SHALL give the space's name
and who sees it. The mark, or the item's menu when the mark is inside a button, SHALL open a card
with the space, who sees it, a way to show only that space, and a way to move or share the item for
members who may.

#### Scenario: Whose photo is it
- **WHEN** a member looks at photos of Family, their own and "Parents"
- **THEN** each has the badge of its space, and a screen reader hears the space with the date

#### Scenario: Show only one space
- **WHEN** a member opens the mark of an item in "Parents" and picks "Show only this space"
- **THEN** every app shows only "Parents" until they show all spaces again

### Requirement: Where a new item goes
A form or page that adds items SHALL say, before they are added, which space they go to and who will
see them, with the space's badge. Pages that upload without a form SHALL let the member pick another
space they can add to.

#### Scenario: Upload to a shared space
- **WHEN** a member picks "Parents" beside Upload in Photos and uploads a photo
- **THEN** the reminder says "Parents" and who is in it, and the photo is in "Parents"
