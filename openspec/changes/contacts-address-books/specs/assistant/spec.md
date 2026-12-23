## ADDED Requirements

### Requirement: Contact tools
The contact tools SHALL include `address_books` (the books an agent may use, with their access),
`search_contacts`, `contact_details`, `add_contact` and `update_contact`. The write tools SHALL name
a book by name or id. By default they use the Family default book, or the member's own default
book when `private` is set.

#### Scenario: Add to a named book
- **WHEN** the assistant calls `add_contact` with `address_book: "Work"` and Work has write access
- **THEN** the contact is created in Work
