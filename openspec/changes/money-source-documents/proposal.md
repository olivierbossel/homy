## Why
An expense or a recurring charge made from a document doesn't show where it came from, so a
member can't get back to the receipt or the contract from Money. The bill sheet shows its
document, but its "Open document" link only opens the Documents page, not the document itself.
The documents-entries change left these links to Money.

## What Changes
- The transaction sheet and the recurring charge sheet show "Source document" with the
  document's title, and the link opens it.
- The bill sheet's "Open document" link opens the bill's document.

## Impact
- App:
  - `apps/money/accounts/page.tsx`, `apps/money/subscriptions/page.tsx`: `SourceDocumentLink`
  - `apps/money/invoices/page.tsx`: `?open=` on the link
- e2e:
  - `documents-entries.spec.ts`: from the three Money sheets back to their documents
