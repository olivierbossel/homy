# contacts Specification

## Purpose
Gives a household its address books: people and organisations, who may see and change them, their
links to the rest of Homy, and sync with devices, contacts apps and outside accounts.

## Requirements

### Requirement: Address book
Members SHALL create, search, edit and delete contacts (people and organisations). Every contact
SHALL belong to one address book and be visible to whoever can see that book. A search SHALL
match names, organisation, emails, phones and groups, in the books the member can see and
doesn't hide.

#### Scenario: Search
- **WHEN** a member searches for "favre"
- **THEN** the contact "Dr Anne Favre" is returned, and contacts of other households are not

#### Scenario: Private contact
- **WHEN** a member adds a contact to an address book in their own space
- **THEN** another adult member doesn't find it, and opening it answers 404

### Requirement: Linked activity
The server SHALL list the invoices, subscriptions, documents and upcoming events that mention a
contact's name or organisation, with the amount paid to it over the last 12 months.

#### Scenario: Bills of an organisation
- **WHEN** the contact "Swisscom" exists and two paid invoices have the payee "Swisscom (Schweiz) AG"
- **THEN** its activity lists both invoices and totals their amounts

### Requirement: Birthdays and vCard
The calendar SHALL show the birthdays of the contacts a member can see, in books they don't
hide, as yearly all-day items. Members SHALL import vCard files into a book they choose (upserting
by UID) and export one book or all the books they see as vCard.

#### Scenario: Import then export
- **WHEN** a vCard with two contacts is imported twice into the same book
- **THEN** the book has two contacts, and the export contains both `FN` lines

#### Scenario: Birthday item
- **WHEN** a contact was born on 1990-03-14
- **THEN** the calendar range for March 2027 has a `birthday` item on 2027-03-14 with age 37

#### Scenario: Hidden book
- **WHEN** a member hides the book of a contact with a birthday
- **THEN** that birthday leaves their calendar but stays in the other members'

### Requirement: Address books
Members SHALL be able to create several address books, each with a name, a color and a space:
their own or the Family's. Each space SHALL have a default book, used when a contact names a
space but no book; a default book SHALL NOT be deleted. Deleting a book SHALL delete its
contacts. Existing contacts SHALL move to the Family default book.

#### Scenario: Contact by space
- **WHEN** a client creates a contact with `space: mine` and no book
- **THEN** the contact is in the member's default book

#### Scenario: Delete the default
- **WHEN** a member deletes a default address book
- **THEN** the server answers 400

### Requirement: Who manages address books
Every member SHALL be able to create, change and delete address books in their own space. Only
the owner and admins SHALL create, change, delete or move Family books; every member SHALL still
see Family books and add, change and delete contacts in them.

#### Scenario: Member adds a Family book
- **WHEN** a member who is not an admin creates an address book in the Family space
- **THEN** the server answers 403

#### Scenario: Member edits a Family contact
- **WHEN** a member who is not an admin changes a contact in a Family book
- **THEN** the change is saved

### Requirement: Hidden address books
A member SHALL be able to hide an address book from their own view; the contact list SHALL
leave out hidden books for that member only.

#### Scenario: Hide the Family book
- **WHEN** a member hides the Family book
- **THEN** its contacts leave their list but stay in the other members'

### Requirement: Agent access per address book
Each address book SHALL have an agent access level: none, read or write (write by default for a new
book). The assistant, the MCP endpoint and chat channels SHALL only read contacts of books with read
or write access, and SHALL only create or change contacts in books with write access.

#### Scenario: New book
- **WHEN** a member creates an address book without choosing its agent access
- **THEN** agents can read, add and change its contacts

#### Scenario: Book closed to agents
- **WHEN** a book has agent access none and an agent searches contacts over MCP
- **THEN** its contacts are not in the result

#### Scenario: Read-only book
- **WHEN** an agent calls `add_contact` for a book with read access
- **THEN** the call fails and no contact is created

### Requirement: Contact fields
A contact SHALL carry a structured name (prefix, given, middle, family, suffix), a nickname,
phonetic given and family names, an organisation, a job title and a department. It SHALL also
carry labeled lists of phones, emails, postal addresses (street, city, region, postal code,
country), websites, messaging and social profiles, related people and dates. On top of these: a
birthday, notes, groups, and a favourite flag.

#### Scenario: A full contact
- **WHEN** a member saves a contact with a structured name, a postal address and a birthday
- **THEN** the contact shows each of them in its own field

### Requirement: Contact fields in vCards
A contact's fields SHALL round-trip through vCard 3.0 and 4.0, including Apple's `X-ABLabel`
labels.

#### Scenario: Labeled phone
- **WHEN** a member saves a phone `+41 79 123 45 67` labeled "mobile" and imports a vCard with
  `item1.TEL:+41 21 555 00 00` and `item1.X-ABLabel:Cabinet`
- **THEN** the contact shows both numbers with their labels, and the export writes them back

### Requirement: Contact photos
A member SHALL be able to set, replace and remove a contact's photo. The server SHALL store it
as a square JPEG of at most 512 px, serve it with an ETag, and carry it in vCard import and
export.

#### Scenario: Upload a photo
- **WHEN** a member uploads a 3000×2000 photo for a contact
- **THEN** the contact's photo is a 512×512 JPEG and the contact list shows it

#### Scenario: Photo in a vCard
- **WHEN** a vCard with an inline `PHOTO` is imported
- **THEN** the contact has that photo

### Requirement: Household member link
A contact SHALL be linkable to a member of the household, at most once per address book.

#### Scenario: Link a member
- **WHEN** a member links a contact to another member of the household
- **THEN** the contact shows that it is a household member, and linking a second contact of the
  same book to that member is refused

### Requirement: Duplicates and merge
The app SHALL list likely duplicates among the contacts a member can change: the same email, the
same phone number (digits only), or very similar names. A member SHALL merge them into one
contact. The kept contact keeps its own values and takes the others' values where it has none.
Phones, emails, addresses, websites, profiles, related people, dates and groups SHALL be
combined. The merged contacts SHALL be deleted.

#### Scenario: Same email
- **WHEN** two contacts in the Family book share `anne@favre.ch`
- **THEN** they are listed as duplicates, and merging them leaves one contact with both phone
  numbers

### Requirement: Copy and move
A member SHALL copy or move a contact to another address book they can write. When their books
are in several spaces, the menus SHALL list them under the name of their space.

#### Scenario: Move to Mine
- **WHEN** a member moves a Family contact to their own book
- **THEN** other members no longer see it

#### Scenario: Two books with the same name
- **WHEN** a parent opens "Copy to" on a Family contact, and their own book and their child's are both called Personal
- **THEN** one is under Mine and the other under the child's space

### Requirement: Share a contact
A member SHALL download one contact as a vCard file and show it as a QR code that a phone camera
can add.

#### Scenario: Share as a file
- **WHEN** a member shares a contact
- **THEN** they get a `.vcf` with that contact only, including its photo

### Requirement: CardDAV access
The server SHALL serve each member's visible address books over CardDAV at `/dav/addressbooks/`,
with discovery at `/.well-known/carddav` and through `addressbook-home-set` on the principal.
Clients SHALL be able to list the books, read the contacts, create, change and delete them with
ETag preconditions, and sync with `sync-collection`.

#### Scenario: Phone adds a contact
- **WHEN** a CardDAV client PUTs a new card to the Family book with `If-None-Match: *`
- **THEN** the server answers 201 with an ETag, and the contact is in every member's list

#### Scenario: Stale write
- **WHEN** a client PUTs a card with an `If-Match` ETag that is no longer current
- **THEN** the server answers 412 and the contact is unchanged

#### Scenario: Another member's book
- **WHEN** a client asks for an address book in another member's own space
- **THEN** the server answers 404

#### Scenario: Read-only book
- **WHEN** a client PUTs a card to a read-only book
- **THEN** the server answers 403

### Requirement: CardDAV follows Homy
Any change made in Homy to a contact (the app, the assistant, a merge, a move, a photo) SHALL
appear in the next sync. When the Contacts app is off, the CardDAV paths SHALL answer 404 while
CalDAV keeps working.

#### Scenario: Sync after an edit in Homy
- **WHEN** a member renames a contact in the app after a client synced
- **THEN** a `sync-collection` with the client's token lists that contact with a new ETag

#### Scenario: Contacts off
- **WHEN** the household turns Contacts off
- **THEN** `/dav/addressbooks/` answers 404 and the principal no longer lists an address book home

### Requirement: Contact data round trip
Properties a contacts app sends that Homy doesn't model SHALL be kept and served back, also after
the contact is changed in Homy. Homy-only fields (favorite, household member link) SHALL survive a
client's write. A card without a photo SHALL remove the contact's photo, unless it has a photo
Homy can't read.

#### Scenario: Unknown property survives an edit in Homy
- **WHEN** a client PUTs a card with `X-CUSTOM:1` and a member then changes its phone in the app
- **THEN** a GET returns the new phone and `X-CUSTOM:1`

### Requirement: Contact groups over CardDAV
Apple group cards (`X-ADDRESSBOOKSERVER-KIND:group`) SHALL map to the contacts' groups: a group
card's members get the group, others in the book lose it, and a renamed group is renamed on its
members. A group card SHALL list the book's contacts that have its group, also after groups change
in Homy.

#### Scenario: Group made on a Mac
- **WHEN** a client PUTs a group card "School" listing two contacts' UIDs
- **THEN** both contacts have the group "School" in Homy

#### Scenario: Group changed in Homy
- **WHEN** a member adds "School" to a third contact in the app
- **THEN** the next sync lists the group card with a new ETag, and its members include the third contact

### Requirement: Contacts device setup
Adding Homy to a device SHALL include the member's address books when Contacts is on: the Apple
profile SHALL carry a CardDAV account next to the CalDAV one, under one app password, and the
Android "Homy" account SHALL sync the phone's contacts both ways, one group per address book.

#### Scenario: Apple profile with contacts
- **WHEN** a member with Calendar and Contacts on opens a profile link
- **THEN** the profile has a CalDAV and a CardDAV account for their email and one new app password

#### Scenario: Contacts only
- **WHEN** Calendar is off and Contacts is on
- **THEN** the profile link can be made from Contacts and has only the CardDAV account

#### Scenario: Android contacts
- **WHEN** a member adds Homy contacts on Android
- **THEN** the Homy account syncs their address books, and contacts edited in the phone's contacts app sync back

### Requirement: Contacts device setup offer
When Contacts is on and the device can add contacts, the Contacts page SHALL offer it once. The
member SHALL be able to dismiss it, and the Contacts Sync dialog SHALL always offer it with the
server address, the username and app passwords.

#### Scenario: Dismiss
- **WHEN** the member dismisses the offer
- **THEN** it doesn't come back on that device

### Requirement: External address books
A member SHALL add address books of their connected accounts to Homy and keep them in sync both
ways:
- Google, iCloud, Fastmail, Nextcloud and other servers SHALL sync over CardDAV, and Microsoft
  accounts over Microsoft Graph.
- Each book SHALL go into a space the member can edit, their own space by default, and SHALL be
  seen like any book of that space.

#### Scenario: Add a CardDAV address book
- **WHEN** a member connects a CardDAV server and adds its "Friends" book to their space
- **THEN** the book's contacts appear in Contacts, in a book named "Friends" only that member sees

#### Scenario: Microsoft contacts
- **WHEN** a member adds the contacts folder of a Microsoft connection
- **THEN** its contacts appear with their names, emails, phones, addresses, company and birthday, and a phone number added in Homy reaches Microsoft

### Requirement: Address book sync
Changes made in Homy to an external address book (the app, the assistant, a phone over CardDAV, a
merge, a move out of the book, a deletion, a photo) SHALL be sent to the account at the next sync,
then the account's changes SHALL be read. When both changed the same contact, the account's
version SHALL win.

#### Scenario: Edit in Homy
- **WHEN** a member renames a contact of a synced book in Homy
- **THEN** the next sync sends the new card to the account, which then has the new name

#### Scenario: Edit on the account
- **WHEN** a contact is deleted on the account
- **THEN** after the next sync it is gone from the book in Homy

#### Scenario: Both changed
- **WHEN** a contact was changed in Homy and on the account since the last sync
- **THEN** after the sync the book holds the account's version

### Requirement: When address books sync
Address book sync SHALL run every 15 minutes, right after a book is added, and when the member
checks the connection. A failed sync SHALL be shown on the book, and a refused sign-in on the
connection.

#### Scenario: A failed sync
- **WHEN** the sync of an external book fails
- **THEN** the book shows the failure

### Requirement: Read-only books and groups of an account
A book the account doesn't let the member change SHALL be read-only in Homy. Group cards SHALL be
read from the account; groups changed in Homy SHALL stay in Homy.

#### Scenario: A read-only book
- **WHEN** a member opens a book their account does not let them change
- **THEN** the book is read-only in Homy

### Requirement: Colors of address books
Contacts SHALL show the color of their address book, and the icon of its space when several spaces are selected and it is not the member's own. The panel of address books SHALL list them under the name
of the space each is in, Mine first, then Family, then the others. Family's default
address book SHALL be made blue, a member's own violet, and a shared space's in the color the fewest address books of the household have, and the form for a new one SHALL start on the color the
fewest of the address books the member sees have.

#### Scenario: Grouped by space
- **WHEN** a member with Mine and Family selected opens Contacts
- **THEN** the panel lists their own address books under "Mine" and the household's under "Family"

#### Scenario: Default color
- **WHEN** a household is created
- **THEN** its Family address book and the owner's own are blue and violet

#### Scenario: A new one
- **WHEN** a member whose address books are violet and blue adds one
- **THEN** the form starts on a color neither has

### Requirement: Links to address books
The system SHALL let a member who is not a guest make one link to one or several address books they
see, that anyone holding it can open without an account. A link MAY expire, MAY ask for a password
and MAY forbid saving the contacts. The member
MAY give it a name, which visitors and the lists of links show in place of the names of its books. The member SHALL be able to copy the link again, change it and stop it; a
household manager SHALL be able to see and stop every link. A link made by a member whose uploads
need approval SHALL work only once a guardian approves it.

#### Scenario: Two books in one link
- **WHEN** a member shares the books School and Club by link
- **THEN** a visitor sees the contacts of both, and those of no other book

#### Scenario: A password first
- **WHEN** a visitor opens a link with a password
- **THEN** they see neither the contacts, the name of the link nor the names of the books until they
  give it

#### Scenario: A name of its own
- **WHEN** a member names a link "Class parents"
- **THEN** visitors see that name at the top, and the lists of links show it with its books

#### Scenario: Stopped
- **WHEN** the member stops the link
- **THEN** opening it says the link doesn't work

#### Scenario: A child's link
- **WHEN** a child makes a link
- **THEN** it doesn't work until a guardian approves it on the Shared page

#### Scenario: Changed
- **WHEN** a member changes the name, the end, the password, what it allows or the address books of a link
- **THEN** its address stays the same, and visitors get what it now allows

#### Scenario: A child opens a link further
- **WHEN** a child adds address books to a link, lets visitors do more, removes its password or its end
- **THEN** the link waits for a guardian again

### Requirement: What a link to address books shows
A link SHALL show its books as its creator sees them now. A book SHALL leave the link once it is
deleted or its creator can no longer see it, and the link SHALL stop working when no book is left,
when its creator leaves the household or can't use Contacts. Visitors SHALL be able to search and
read the contacts and, when the link allows it, save one or all of them as a `.vcf` file. They SHALL
never get groups, favorites or the household member a contact is, and SHALL get notes only when the
link includes them.

#### Scenario: A contact added later
- **WHEN** a member adds a contact to a shared book
- **THEN** the link shows it

#### Scenario: Private notes
- **WHEN** a link doesn't include notes
- **THEN** neither the page nor the `.vcf` file has them

### Requirement: Changes through a link to address books
A link to address books SHALL only show them unless the member who makes it lets people add, change
and delete contacts; that option SHALL be off by default. With it, visitors SHALL be able to add
contacts to the link's books, change them and delete them, only in books that aren't read-only and
that the link's creator can change at that time. What visitors don't see of a contact SHALL stay as
it is. The lists of links SHALL say which links let people make changes.

#### Scenario: Off by default
- **WHEN** a member makes a link without touching the option
- **THEN** visitors see no way to change contacts, and the server refuses it

#### Scenario: A visitor corrects a number
- **WHEN** a visitor changes the phone number of a contact through a link that allows it
- **THEN** the household sees the new number, and the contact keeps its groups and private notes

#### Scenario: Another book
- **WHEN** a visitor asks to change a contact of a book the link doesn't show
- **THEN** the server answers that it doesn't exist

#### Scenario: The creator can no longer change the book
- **WHEN** the link's creator may only read the space of a book
- **THEN** visitors can still see its contacts but not change them

### Requirement: Share a contact or a default book in Homy
Sharing a contact SHALL move it to the default address book of the space of the people picked, made when
missing. A default address book SHALL be shareable like any other; the space it leaves SHALL get a new,
empty default book.

#### Scenario: Share the default book
- **WHEN** a member shares their default address book with Marc
- **THEN** Marc sees it with its contacts, and the member has a new, empty default book

### Requirement: Delete a link that is over
The member who made a link to address books, or a household manager, SHALL be able to delete it for good once it
no longer works. A link that still works SHALL be stopped first.

#### Scenario: Still working
- **WHEN** a member asks to delete a link that works
- **THEN** the system refuses, and the link still works

#### Scenario: Stopped
- **WHEN** a member deletes a link they stopped
- **THEN** no list of links shows it any more
