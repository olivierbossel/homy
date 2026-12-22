# Proposal

## Why

A household keeps contracts, IDs, certificates, manuals and scans. They need a place that
stores files safely and finds them again by words, meaning, tag or folder. The inbox,
invoices and the assistant all build on this.

## What Changes

- New `homy-storage` crate. It is an `object_store` blob store: the local filesystem by default
  (`HOMY_DATA_DIR/files`), or any S3-compatible bucket (`HOMY_S3_*`).
- Tables `files`, `folders` and `documents`.
  - Documents carry a title, kind, date, notes, tags (`text[]`) and extracted text.
  - Search uses a `tsvector` and a pgvector `embedding`.
- Upload is a multipart `POST /documents`. Files are content-addressed per household by SHA-256,
  so uploading the same file twice reuses the blob.
- A background job, `document.index`, extracts text:
  - PDFs: their text layer.
  - Plain text: as is.
  - Images: an AI transcription, when AI is on.
  - It then proposes a title, tags and a date when the user left them empty. It also embeds the
    text when an embedder is available.
- Hybrid search: full-text and trigram matches are merged with vector similarity using
  reciprocal rank fusion. Search falls back to text only when AI is off.
- Other endpoints: list, get, update, delete, download the file, folders CRUD, and tag counts.
- App: a Documents module with search, folder and tag filters, upload (button and drop),
  a detail sheet with preview, editing, download and delete.

## Capabilities

### New Capabilities
- `documents`: storing, organising, previewing and finding household documents.

### Modified Capabilities
- None.

## Non-goals

- Thumbnails, versioning, sharing links, OCR of PDFs that have no text layer.
- Routing scanned files to invoices or receipts. That is the inbox step.
