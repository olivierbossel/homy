# spaces Specification

## Purpose
Defines who sees what in a household: each item lives in a personal, shared or Family space, and
each member chooses which spaces their apps show.

## Requirements

### Requirement: Personal and Family spaces
Every item SHALL belong to exactly one space of its household: the Family space (every member),
one member's personal space, or a shared space of chosen members. Documents, folders, files,
events, calendars, shopping lists, todo lists, inbox items, photos, albums, accounts, savings goals, address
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
- **merged**: every item in the selected spaces, in one view, marked with their space (see Space mark);
- **summed**: totals that add up the selected spaces, marked with the other spaces a total comes from;
- **none**: data about people, with no space.

#### Scenario: Calendar is merged
- **WHEN** a member has Family events and events in "Parents" and unselects "Parents"
- **THEN** the calendar shows only the Family events

#### Scenario: Budget is summed
- **WHEN** a member selects Family and "Parents"
- **THEN** the budget, the Money overview and net worth add up both

### Requirement: Folder of a space
Each space the API lists SHALL say its folder in Files paths, on connected storages and on a mounted
drive (`shared`, `Ana`, `spaces/Parents`), so that an app can name the space of any path.

#### Scenario: Name a path
- **WHEN** the app shows where `spaces/Parents/Files/will.txt` is
- **THEN** it finds the space whose folder is `spaces/Parents` and shows Parents › Files

### Requirement: One Share window
The app SHALL offer one **Share…** action on everything that can be shared, which opens one window
with the ways the item can be shared: in Homy (who sees it), by link, by email, or as a contact card.
It SHALL show only the ways that the item, the member and the server allow, and no tabs when there is
only one. Guests SHALL NOT be offered links.

#### Scenario: A document
- **WHEN** a member picks Share… in the menu of a document
- **THEN** the window offers to share it in Homy and by link

#### Scenario: One way only
- **WHEN** a member shares a shopping list
- **THEN** the window shows who can see it, without tabs

#### Scenario: A guest
- **WHEN** a guest shares an item they can edit
- **THEN** the window doesn't offer a link

### Requirement: Send a link by email
A member SHALL be able to send a link they made by email, with a few words of theirs, when the server
can send emails and has a public address. Each person SHALL get an email of their own. The email
SHALL NOT contain the link's password. The system SHALL limit how many people a member writes to in
an hour.

#### Scenario: Two people
- **WHEN** a member sends a link to two addresses
- **THEN** each gets an email with the link and the member's words, without the other's address

#### Scenario: A link with a password
- **WHEN** the link has a password
- **THEN** the email says that one is needed and that the member will give it

#### Scenario: A server without mail
- **WHEN** the server can't send emails
- **THEN** the window doesn't offer email

### Requirement: Share in Homy everywhere
Every item of a space that has a Share… action SHALL be shareable in Homy: with nobody, with some
members, or with the members of some spaces, Family among them. For several spaces the item SHALL go in the one
space of everyone in them. A member who can't change who sees it SHALL be shown who does. A contact, an
event, or a file SHALL be shareable without what it is in.

#### Scenario: One contact for one person
- **WHEN** a member shares a contact of theirs with Marc
- **THEN** Marc sees the contact, and the other members don't

#### Scenario: Someone else decides
- **WHEN** a member who doesn't manage Family calendars picks Share… on one
- **THEN** the window says who sees it and offers no change

#### Scenario: One space
- **WHEN** a member shares a list with the space "Parents"
- **THEN** the list is in "Parents", and whoever joins it later sees the list

#### Scenario: Several spaces
- **WHEN** a member shares a list with "Parents" and "Garden"
- **THEN** everyone in one of them sees the list, and nobody else

### Requirement: Sharing has one place in menus
In the menu of any item or page, the actions about who sees it SHALL be together after the item's own
actions, starting with Share…, and only what deletes SHALL come after them.

#### Scenario: Two apps
- **WHEN** a member opens the menu of a contact, then the menu of a file
- **THEN** Share… is in the last part before the one that deletes, in both

### Requirement: A page of everything a member shares
The app SHALL have a page, Shared, that lists what the member shares: their links of every kind, and
the items they added that others see in Homy. It SHALL open from the account menu, the command palette,
a shortcut and the Share window; the former address of the links in Settings SHALL lead to it. Every
kind of link and every kind of item that can be shared SHALL be on it, those added later too. Guests
SHALL only see what they share in Homy.

#### Scenario: Links of every kind
- **WHEN** a member has a link to a folder and a link to a calendar
- **THEN** both are in one list, the newest first, which can be filtered by kind and searched

#### Scenario: A guest
- **WHEN** a guest opens the page
- **THEN** it shows what they share in Homy and nothing about links

### Requirement: Manage links from the Shared page
Each link on the Shared page SHALL offer to copy it, change it, stop it, send it by email when Homy can,
show its QR code and go to what it opens. Links that are stopped, refused, expired or whose item is gone
SHALL be hidden until the member asks for them, and SHALL then offer to be deleted for good; an expired
link SHALL also offer to be changed, to work again. Managers SHALL be able to list everyone's links, and
to approve or refuse those of children.

#### Scenario: Change a link
- **WHEN** a member picks Change on a link
- **THEN** the Share window opens on that link's settings, and saving keeps its address

#### Scenario: Stop, then delete
- **WHEN** a member stops a link
- **THEN** it leaves the list, is under "Stopped and expired", and can be deleted there for good

### Requirement: Manage what is shared in Homy
The system SHALL list the items the member added that are in Family or a shared space, or that wait for
a guardian to go there, whatever spaces the member selected, with who sees each. It SHALL leave out the
items of apps that are off, a contact or an event that is there with its book or calendar, and what is
in a listed folder of Files. The member SHALL be able to open each item, change who sees it and make it theirs alone.

#### Scenario: Only me
- **WHEN** a member picks Only me on a list in Family
- **THEN** the others no longer see it, it leaves the page, and Undo shares it again

#### Scenario: Waiting for a guardian
- **WHEN** a child picks Only me on a document that waits for approval
- **THEN** the request is taken back, and no guardian is asked any more

#### Scenario: Added by someone else
- **WHEN** another member added an item to Family
- **THEN** it isn't on the page of the member who only sees it

#### Scenario: A calendar of the Family
- **WHEN** a member who doesn't manage the household made a calendar of the Family
- **THEN** the page lists it, without a way to change who sees it

### Requirement: Act on several shared things at once
The Shared page SHALL let the member pick several rows of a tab, or all of them including those not loaded yet, and act on
them together: copy, stop or delete links for good, and change who sees items or make them the member's alone.
Managers SHALL be able to approve or refuse the picked links of children. An action SHALL be offered only when a picked row
allows it, and SHALL only apply to those that do. Stopping and deleting links SHALL ask first, with their number.
When some can't be changed, the others SHALL still be, and the member SHALL be told and keep those selected. Changing the
tab, the filters or the search SHALL start the selection again.

#### Scenario: Stop several links
- **WHEN** a member picks a link to a folder and one to a calendar, picks Stop and confirms
- **THEN** both stop working and leave the list

#### Scenario: Only me for several
- **WHEN** a member picks a list and a folder that Family sees, and picks Only me
- **THEN** the others see neither any more, and one Undo shares both again

#### Scenario: The same people for several
- **WHEN** a member picks two items, picks Change who sees it and one person
- **THEN** that person sees both, and the others neither

#### Scenario: One fails
- **WHEN** one of three picked links can't be stopped
- **THEN** the two others are, and the page says so and keeps the third one picked

#### Scenario: Not a manager
- **WHEN** a child picks links of theirs that wait for approval
- **THEN** the page doesn't offer to approve them
