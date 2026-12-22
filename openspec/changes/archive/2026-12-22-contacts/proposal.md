# Proposal

## Why

A household deals with the same people and organisations again and again: the dentist, the
landlord, the insurer, the grandparents. Homy should keep their details in one shared address
book, connect them to the bills, subscriptions, documents and events that mention them, and put
birthdays on the calendar.

## What Changes

- **Contacts:** a person or an organisation, with:
  - name and, for people, the organisation they belong to
  - several emails and phone numbers
  - postal address, birthday, notes, tags, and a favourite flag
- **Endpoints:**
  - list with search (name, organisation, email, phone, tags) and a favourites filter
  - create, get, update and delete
- **Activity (`GET /contacts/{id}/activity`):** matches records by the contact's name and
  organisation, with no manual linking:
  - invoices (with the total paid over the last 12 months)
  - subscriptions
  - documents
  - upcoming events
- **Birthdays** appear on the calendar as all-day `birthday` items.
- **vCard:**
  - `POST /contacts/import` reads vCard 3.0 and 4.0 files and upserts by `UID`
  - `GET /contacts/export.vcf` exports every contact
- **App:**
  - a Contacts module with a searchable, alphabetical list and favourites
  - a contact sheet with tap-to-call and tap-to-mail, an edit form and linked activity
  - vCard import and export

## Capabilities

### New Capabilities
- `contacts`: the household address book, its links to other records, birthdays and vCard.

## Non-goals

- CardDAV sync and photo avatars (later).
- Merging duplicate contacts.
