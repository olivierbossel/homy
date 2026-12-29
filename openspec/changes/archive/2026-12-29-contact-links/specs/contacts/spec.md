## MODIFIED Requirements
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

## ADDED Requirements
### Requirement: Links to address books
The system SHALL let a member who is not a guest make one link to one or several address books they
see, that anyone holding it can open without an account. A link MAY expire, MAY ask for a password
and MAY forbid saving the contacts. The member SHALL be able to copy the link again and stop it; a
household manager SHALL be able to see and stop every link. A link made by a member whose uploads
need approval SHALL work only once a guardian approves it.

#### Scenario: Two books in one link
- **WHEN** a member shares the books School and Club by link
- **THEN** a visitor sees the contacts of both, and those of no other book

#### Scenario: A password first
- **WHEN** a visitor opens a link with a password
- **THEN** they see neither the contacts nor the names of the books until they give it

#### Scenario: Stopped
- **WHEN** the member stops the link
- **THEN** opening it says the link doesn't work

#### Scenario: A child's link
- **WHEN** a child makes a link
- **THEN** it doesn't work until a guardian approves it in Shared links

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
