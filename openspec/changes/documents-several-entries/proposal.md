## Why
A document gives at most one entry of each kind. An insurance letter often covers several
policies (household contents, liability, car), and a letter can set several dates (an expert's
visit, then a renewal deadline). Only the first ever becomes a subscription or an event, and once
one is added or dismissed the others are gone.

## What Changes
- **The reader reads lists.** It reads each regular payment the document sets, and each
  appointment or deadline, up to 5 of each. Readings made before this change hold one of each
  and keep working.
- **One suggestion per payment and per appointment.** Each suggestion has a key
  (`subscription:1`, `event:0`). Adding or dismissing one settles that one only; the others stay.
- **Dismissing.** `POST …/entries/{target}/dismiss?key=event:1` dismisses one suggestion. Without
  a key, every suggestion of that kind is dismissed, as before.
- **Unchanged:** a bill and an expense stay one per document. A receipt is one payment, and
  splitting it across categories would need split transactions in Money.
- **Documents linked before this change** keep their behaviour: a kind already linked stays
  settled as a whole.
- **Assistant:** `add_document_entry` and `dismiss_document_entry` take an optional `key`, and
  `document_entries` shows each suggestion's key.

## Non-goals
Several bills or expenses from one document. Splitting a receipt across categories. Adding an
entry the reading didn't suggest.

## Impact
- Server:
  - `reader`: `recurrings` and `appointments` in the extraction schema, `Extraction::payments` and `Extraction::appointments`
  - `documents::entries`: keys, settling, `dismiss` by key
  - the dismiss route: `key` query parameter
  - the assistant tools
- Client:
  - the generated API client
  - the dismiss hook
  - one form per suggestion in the document sheet
