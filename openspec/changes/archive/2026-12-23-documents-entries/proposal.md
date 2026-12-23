## Why
A document often means work in another app. An invoice is a bill to pay, a receipt is an expense,
a contract is a subscription, and a letter sets an appointment. Today the Inbox turns Swiss
QR-bills into bills, and nothing else. A member copies the rest by hand, and nothing links the
entry back to the paper it came from.

## What Changes
- **Suggestions from a document**: once a document is read, its sheet suggests the entries it
  could give, for the apps that are on. Each one is pre-filled and editable, and the member adds
  it or dismisses it:
  - invoice → bill (Invoices)
  - receipt → expense (Accounts). The receipt is attached to the matching bank transaction
    (same amount, within 3 days) when one exists; otherwise a new expense is suggested on an
    account, with a category.
  - contract or policy → subscription (Subscriptions)
  - letter with an appointment or deadline → event (Calendar), at the time in the member's time
    zone
- **Links both ways**: a document shows the entries made from it, and each can be unlinked. An
  entry knows its source document. The calendar event sheet shows it, and a route serves it to
  the other apps.
- **Automatic entries**, as a household setting:
  - Off
  - Exact, the default: bills from Swiss QR-bills
  - Confident: also anything the AI reads with confidence ≥ 0.9, and receipts that match a
    transaction
  Appointments are always only suggested. One switch per kind of entry.
- **Reader**: when the matching apps are on, it also reads a receipt's category (from the
  household's categories), a contract's regular payment and a letter's appointment.
- Fix: a page no longer takes another page's `?open=` link while the router moves between them.

## Non-goals
Source-document links on the bill, transaction and subscription pages. Those pages move into the
Money app, which adds them with the shared `SourceDocumentLink`. Several entries of one kind from
one document. Assistant tools for entries. Recurring appointments.

## Impact
- Server:
  - migration `0041_documents_entries`: `document_id` on `transactions`, `subscriptions` and
    `events`; `documents.dismissed_entries`
  - `documents::entries`
  - reader schema
  - automatic entries after indexing
  - routes under `/documents/{id}/entries` and `/documents/sources/{target}/{id}`
- Client:
  - entries hooks and strings
  - the entries panel in the document sheet
  - household settings
  - `SourceDocumentLink`, used in the Calendar event sheet
  - `useOpenParam`
