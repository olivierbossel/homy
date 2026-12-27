## MODIFIED Requirements

### Requirement: Space mark
Every app that shows items of several spaces SHALL mark each item outside the member's own space,
Family included, by a badge in the space's color with its icon. On a photo the mark SHALL be the
space's icon alone, small and white, with the space's name on hover or keyboard focus. A list SHALL show no badge on items
of the member's own space; an item's own view SHALL name its space, Mine included. The accessible name
of every item, in Mine too, SHALL give the space's name and who sees it. The mark, or the item's menu when the mark is inside a button, SHALL open a card
with the space, who sees it, a way to show only that space, and a way to move or share the item for
members who may.

#### Scenario: Whose photo is it
- **WHEN** a member looks at photos of Family, their own and "Parents"
- **THEN** those of Family and "Parents" have the icon of their space and their own have none, and a
  screen reader hears the space of each with the date

#### Scenario: Show only one space
- **WHEN** a member opens the mark of an item in "Parents" and picks "Show only this space"
- **THEN** every app shows only "Parents" until they show all spaces again

### Requirement: Where a new item goes
A form or page that adds items SHALL say, before they are added, which space they go to and who will
see them, with the space's badge. Pages that take files SHALL add them from a window: the
member chooses, drops or pastes files, sees them listed and may leave some out, and picks a space they can
add to. Files dropped or pasted on the page SHALL open that window, and nothing SHALL be sent before it is
confirmed. The window SHALL start each time from where the member's new items go, or from the space of the
shared folder or album it is opened in.

#### Scenario: Upload to a shared space
- **WHEN** a member picks "Parents" in the window of Photos and adds a photo
- **THEN** the window says "Parents" and who is in it, and the photo is in "Parents"

#### Scenario: Files dropped on the page
- **WHEN** a member drops two photos on Photos
- **THEN** the window opens with both and "Mine" picked, and neither is uploaded until they confirm

#### Scenario: An earlier choice is not reused
- **WHEN** a member adds a photo to Family and opens the window again
- **THEN** it starts on "Mine"
