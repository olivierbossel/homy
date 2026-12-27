## MODIFIED Requirements

### Requirement: Calendar tools
The calendar tools SHALL include `calendars` (the calendars an agent may use, with their access),
`calendar` (a range), `add_event`, `update_event` and `delete_event`. The write tools SHALL name a
calendar by name or id. `add_event` without one SHALL use the default calendar of the space it names
in `space`, else of the space the member's new items go to.

#### Scenario: Add to a named calendar
- **WHEN** the assistant calls `add_event` with `calendar: "Sport"` and Sport has write access
- **THEN** the event is created in Sport

#### Scenario: Add without naming a calendar
- **WHEN** a member with no preference asks for a new event and names no calendar and no space
- **THEN** the event is in their own default calendar and other adults don't see it

### Requirement: Contact tools
The contact tools SHALL include `address_books` (the books an agent may use, with their access),
`search_contacts`, `contact_details`, `add_contact` and `update_contact`. The write tools SHALL name
a book by name or id. `add_contact` without one SHALL use the default book of the space it
names in `space`, else of the space the member's new items go to.

#### Scenario: Add to a named book
- **WHEN** the assistant calls `add_contact` with `address_book: "Work"` and Work has write access
- **THEN** the contact is created in Work

#### Scenario: A contact for the family
- **WHEN** a member with no preference asks for a new contact, then for one with `space: "family"`
- **THEN** the first is in their own default book and the second in the Family default book
