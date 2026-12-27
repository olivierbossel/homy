## MODIFIED Requirements

### Requirement: The focus space
Scoped views given no space SHALL show the focus space, else the space the member chose for new
items, else Family. A new item given no space SHALL go to the focus space when the member may add to
it, else where the member's new items go (see "Mine is the normal space").

#### Scenario: Focus drives the budget
- **WHEN** a member's focus is "Parents" and the budget is asked for with no space
- **THEN** it is the budget of "Parents"

#### Scenario: New items follow the focus
- **WHEN** a member's focus is "Parents" and they add an account without naming a space
- **THEN** the account is in "Parents"

### Requirement: Space mark
Every app that shows items of several spaces SHALL mark each item outside the member's own space,
Family included, by a badge in the space's color with its icon. A list SHALL show no badge on items
of the member's own space; an item's own view SHALL name its space, Mine included. The accessible name
of every item, in Mine too, SHALL give the space's name and who sees it. The mark, or the item's menu when the mark is inside a button, SHALL open a card
with the space, who sees it, a way to show only that space, and a way to move or share the item for
members who may.

#### Scenario: Whose photo is it
- **WHEN** a member looks at photos of Family, their own and "Parents"
- **THEN** those of Family and "Parents" have the badge of their space and their own have none, and a
  screen reader hears the space of each with the date

#### Scenario: Show only one space
- **WHEN** a member opens the mark of an item in "Parents" and picks "Show only this space"
- **THEN** every app shows only "Parents" until they show all spaces again

## ADDED Requirements

### Requirement: Mine is the normal space
A new item of any app that names no space SHALL go to the member's own space, unless the member chose
Family in "New items go to". This SHALL hold in the app, through the assistant and MCP, from chats and
mail, and for calls to the API. An item added inside a shared place (a calendar, a book, a list, a
folder, an album) SHALL go to the space of that place. An item that no known member added SHALL go to
Family. Items already in Homy SHALL stay in their space. Choices of a space SHALL list Mine first.

#### Scenario: Nothing is shared by accident
- **WHEN** a member with no preference adds a shopping list, an event, a contact, a bill, a
  subscription, a goal, an account, a folder and an album without naming a space
- **THEN** each is in their own space, and another adult member sees none of them

#### Scenario: A member who shares by default
- **WHEN** a member's preference is Family and they add an event without naming a space
- **THEN** the event is in the Family default calendar
