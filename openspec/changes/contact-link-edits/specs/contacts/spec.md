## ADDED Requirements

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
