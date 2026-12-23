# contacts Specification

## Purpose
TBD - created by archiving change contacts. Update Purpose after archive.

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
Each address book SHALL have an agent access level: none, read or write (read by default). The
assistant, the MCP endpoint and chat channels SHALL only read contacts of books with read or
write access, and SHALL only create or change contacts in books with write access.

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
birthday, notes, groups, and a favourite flag. These fields SHALL round-trip through vCard 3.0
and 4.0, including Apple's `X-ABLabel` labels.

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
A member SHALL copy or move a contact to another address book they can write.

#### Scenario: Move to Mine
- **WHEN** a member moves a Family contact to their own book
- **THEN** other members no longer see it

### Requirement: Share a contact
A member SHALL download one contact as a vCard file and show it as a QR code that a phone camera
can add.

#### Scenario: Share as a file
- **WHEN** a member shares a contact
- **THEN** they get a `.vcf` with that contact only, including its photo
