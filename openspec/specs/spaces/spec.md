# spaces Specification

## Purpose
Defines who sees what in a household: each item lives in a personal, shared or Family space, and
each member chooses which spaces their apps show.

## Requirements

### Requirement: Personal and Family spaces
Every item SHALL belong to exactly one space of its household: the Family space (every member),
one member's personal space, or a shared space of chosen members. Documents, folders, files,
events, calendars, shopping lists, inbox items, photos, albums, accounts, savings goals, address
books, contacts, bills and subscriptions SHALL all follow this rule.

#### Scenario: Existing items keep their visibility
- **WHEN** the household is upgraded
- **THEN** every item that was in the Family space is in the Family space, every private item is in its owner's personal space, and bills and subscriptions are in the Family space

### Requirement: Which spaces a member sees
A member SHALL see the Family space, their personal space, the shared spaces they belong to, and,
as the household owner or an admin, the personal spaces of child members. An item that is not
visible SHALL answer 404.

#### Scenario: Another adult cannot see a private document
- **WHEN** a member uploads a document to their own space and another adult, the owner included, opens it
- **THEN** the server answers 404

#### Scenario: The owner supervises a child
- **WHEN** a child saves a document to their own space
- **THEN** the household owner can open it and sees it in their list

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

### Requirement: Moving to Family may need approval
Moving a document or photo into any space other than the member's own SHALL ask for approval
instead when the member moving it needs approval; a guardian moving a child's item SHALL share it
directly.

#### Scenario: Child moves their document
- **WHEN** a child with approval on moves their own document to Family
- **THEN** it stays theirs, marked waiting, and appears in the guardian's approvals

#### Scenario: Child shares with one parent
- **WHEN** a child with approval on moves their own photo to a space shared with their mother
- **THEN** it stays theirs, marked waiting, until a guardian shares it

### Requirement: Shared spaces
Members SHALL be able to share items with chosen members of their household. Choosing a set of
members SHALL give the one active shared space whose members are exactly that set, creating it on
first use with a name made of their first names. Its members SHALL be able to rename it, and a
member with the edit role SHALL be able to add or remove members; any member SHALL be able to
leave it.

#### Scenario: A gift list hidden from dad
- **WHEN** the mother shares a shopping list with her daughter
- **THEN** the list is in the space of the mother and the daughter, both can add items, and the father gets 404 for it, in lists and through the assistant

#### Scenario: Same people, same space
- **WHEN** the daughter later shares a document with her mother
- **THEN** it goes to the same shared space, whatever its name is now

### Requirement: Roles in a shared space
A member with the read role SHALL see the items of a shared space but get 403 when changing them
or adding to it. A shared space with items SHALL NOT be deleted.

#### Scenario: Read-only member
- **WHEN** a member with the read role adds an item to a shopping list in that space
- **THEN** the server answers 403

### Requirement: Spaces of a member who leaves
When a member leaves or is removed, their personal space SHALL be kept, hidden from every list, and
the household owner SHALL be able to move its items to Family or delete them. The member SHALL be
removed from every shared space.

#### Scenario: Removed member
- **WHEN** the owner removes a member who had private documents
- **THEN** no member sees those documents, and the owner can move them to Family from the member's former entry

### Requirement: Named spaces
A member SHALL be able to create a shared space with a name and chosen members, each with the `edit`
or `read` role, before anything is in it. The creator SHALL always be in it with `edit`. It SHALL
have at least one other member, all of them in the household, and a name of 1 to 80 characters.
Several spaces MAY have the same members. Sharing an item with exactly a set of members SHALL keep
giving the oldest space of that set.

#### Scenario: Parents
- **WHEN** Mom creates "Parents" with Dad as a reader
- **THEN** both are in it, Mom can edit and Dad can only read, and Léa does not see it

#### Scenario: Same people, two spaces
- **WHEN** Mom also creates "Taxes" with Dad, then shares an item with Dad
- **THEN** "Taxes" is its own space, and the item goes to "Parents", the older one

#### Scenario: Alone
- **WHEN** a member creates a space with no one else
- **THEN** the request is rejected with 400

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

### Requirement: Space lens
Each member SHALL have one space lens per household, kept on the server: the spaces they see that
are hidden from every list, and a focus space. A space they don't see SHALL be dropped from it;
hiding every space SHALL hide none; a hidden or gone focus SHALL be dropped. A space created or
joined later SHALL show.

#### Scenario: New space shows
- **WHEN** a member who hides Family creates "Taxes"
- **THEN** what is in "Taxes" shows in their lists

### Requirement: What the space lens hides
Lists, Today, the Inbox and the assistant's list tools SHALL leave spaces hidden by the lens out,
while an item in a hidden space SHALL still open by id.

#### Scenario: Hidden space
- **WHEN** a member hides "Parents"
- **THEN** its shopping lists, events and bills leave their lists and Today, and a link to one of them still opens it

#### Scenario: Assistant follows the lens
- **WHEN** a member hides "Parents" and asks the assistant for their bills
- **THEN** the bills in "Parents" are not listed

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
