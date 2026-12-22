# contacts Specification

## Purpose
TBD - created by archiving change contacts. Update Purpose after archive.

## Requirements

### Requirement: Address book
Members SHALL create, search, edit and delete contacts (people and organisations) with several
emails and phone numbers, an address, a birthday, notes, tags and a favourite flag. Contacts are
shared by the household.

#### Scenario: Search
- **WHEN** a member searches for "favre"
- **THEN** the contact "Dr Anne Favre" is returned, and contacts of other households are not

### Requirement: Linked activity
The server SHALL list the invoices, subscriptions, documents and upcoming events that mention a
contact's name or organisation, with the amount paid to it over the last 12 months.

#### Scenario: Bills of an organisation
- **WHEN** the contact "Swisscom" exists and two paid invoices have the payee "Swisscom (Schweiz) AG"
- **THEN** its activity lists both invoices and totals their amounts

### Requirement: Birthdays and vCard
The calendar SHALL show contacts' birthdays as yearly all-day items. Members SHALL import vCard
files (upserting by UID) and export the address book as vCard.

#### Scenario: Import then export
- **WHEN** a vCard with two contacts is imported twice
- **THEN** there are two contacts, and the export contains both `FN` lines

#### Scenario: Birthday item
- **WHEN** a contact was born on 1990-03-14
- **THEN** the calendar range for March 2027 has a `birthday` item on 2027-03-14 with age 37
