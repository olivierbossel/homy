## Why
Scans get a text layer when they are read with the local OCR. Scans stored earlier, and scans
read while the local OCR was off, have none, so they still can't be searched outside Homy. Scans
from before the text layer also lack the "Homy scan" mark, so Homy didn't recognise them as its
own scans.

## What Changes
- **Older scans are recognised.** Homy recognises its scans from before they were marked, by
  their layout:
  - one image per page and nothing else;
  - no font and no document info;
  - the page count matches the images.

  Rebuilt, they carry the mark.
- **A background job, `documents.text_layers`,** checks each PDF document once. A Homy scan
  without text is read with the local OCR, rebuilt with its text layer, and its file swapped.
  - It doesn't classify again, call the AI, or change the document's text, title or tags.
  - It runs only while Documents is on and the household reads with the local OCR, so
    documents wait for that.
  - Files of imported folders and PDFs from elsewhere are never changed.
- **The job is queued:**
  - at server start, for households that read with the local OCR;
  - when a household chooses the local OCR for reading documents;
  - when the OCR model a household chose finishes downloading.
- It shows in Activity as "Making scans searchable".

## Impact
- Migration `0042_documents_text_layers`: `documents.text_layer_checked`.
- Server:
  - `scan::pdf::parse` also takes unmarked scans
  - `documents::text_layers` (the job, `backfill`, `backfill_all`)
  - the triggers in `main.rs`, the `ai` routes and `models`
  - the worker handler
- Client: the Activity label (EN/FR).
