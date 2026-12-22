# Proposal

## Why

Bills are the most stressful household paperwork: forgetting one costs money. Homy should hold
every bill with its amount, due date and payment details, show what is due soon, and turn a
photographed Swiss QR-bill into a ready-to-pay invoice without retyping anything.

## What Changes

- **Invoices table.** Each invoice records:
  - payee, `amount_minor` and currency
  - issue and due dates, and a status: `open`, `paid` or `cancelled`
  - `paid_on`, reference, IBAN and notes
  - an optional linked document
- **Endpoints:**
  - list (with filters and search), create, get, update and delete
  - `pay` and `reopen`
  - a `summary`: totals open per currency, overdue and due within 7 days
  - `parse-qr`, which turns a QR-bill payload into fields
- **Swiss QR-bill (SPC 0200) support.**
  - A payload parser for the QR code's text.
  - QR decoding from images with `rqrr`.
  - When an inbox photo contains a QR-bill, its exact data overrides what the AI guessed. The
    item is filed as an invoice automatically.
- **Inbox.** Items can now be filed as an `invoice`. This creates both the document and the
  invoice.
- **App.**
  - An Invoices module: a "to pay" summary, open and paid lists, a detail sheet with copyable
    payment details and the linked document, a new-invoice form, and mark paid.
  - The Today "To pay" panel shows bills that are overdue or due soon.
  - The inbox gains a "File as invoice" button.

## Capabilities

### New Capabilities
- `invoices`: bills to pay, payment status and Swiss QR-bill support.

### Modified Capabilities
- `inbox`: adds the `invoice` filing target and QR-bill auto-filing.

## Non-goals

- Paying from Homy (no e-banking integration).
- Push reminders (these come with the agent integration).
- QR decoding inside PDFs (would need rasterising).
