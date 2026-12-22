# Design

## Shared file storage
- Storing a blob and inserting its `files` row moves into `homy-core::files::store`.
  Documents and the inbox both use it.
- A blob is now garbage-collected only when neither a document nor an inbox item still
  references its `files` row.

## Extraction schema
- Every field is required, and "unknown" is written as `""` or `0`. This keeps the schema valid
  for Claude structured outputs and for Ollama alike.
- The schema contains `kind` (the document kinds), `title`, `date`, `tags`, `text`, `summary`
  and `confidence` (0 to 1).
- It also contains `money`: `{payee, amount, currency, due_date, reference, iban}`, with
  `amount` in major units.

## Auto-filing
- An item is filed as a document without review when its confidence is at least 0.9 and its
  kind is neither `invoice` nor `receipt`.
- Until the invoices module exists, money documents always wait for review.

## Filing
`POST /inbox/{id}/file` takes `{target: "document", title, kind, doc_date, tags, folder_id}`.
1. It creates the document on the same `files` row, so nothing is copied.
2. It sets the item's `status` to `filed` and stores `filed_as` / `filed_id`.
3. The document is marked `indexed` with the item's extracted text. It is embedded through the
   usual index job.
