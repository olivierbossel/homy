# Proposal

## Why

The core promise of Homy is "send a photo and it gets filed". Every file that arrives from the
app, the phone camera or the agent needs one place where it is read, classified and either filed
automatically or handed to a person to confirm.

## What Changes

- **Inbox items.** A new `inbox_items` table. Each item points to a stored file and records:
  - status: `processing`, `review`, `filed`, `dismissed` or `failed`
  - source: `app`, `agent` or `email`
  - the extraction (JSON), confidence, suggested kind, and where the item was filed
- **Processing job.** An `inbox.process` job sends the file to the household's AI. It gets back
  a classification plus the general fields (title, date, tags, text). For invoices and receipts
  it also gets payee, amount, currency, due date, reference and IBAN.
  - With high confidence, the item is filed automatically.
  - Otherwise it waits in `review`.
  - When AI is off, items go straight to review with no suggestions.
- **Routing.** Filing turns an item into a document carrying the confirmed metadata. Later
  modules (invoices, receipts) register further targets on the same `file` endpoint.
- **Endpoints:**
  - multipart `POST /inbox`
  - `GET /inbox` with counts per status
  - `GET /inbox/{id}` and `GET /inbox/{id}/file`
  - `POST /inbox/{id}/file`, `/dismiss`, `/retry`
  - `DELETE /inbox/{id}`
- **App.** An Inbox module: a review queue with a preview beside the extracted fields, one-tap
  "File" or "Dismiss", and uploads by camera or file. The Today "To review" panel shows items
  waiting for review.

## Capabilities

### New Capabilities
- `inbox`: receiving, reading, classifying and routing incoming files.

### Modified Capabilities
- None.

## Non-goals

- Email-in.
- Swiss QR-bill decoding. That comes with invoices.
- Splitting multi-document scans.
