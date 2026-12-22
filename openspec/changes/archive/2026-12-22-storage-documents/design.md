# Design

## Storage
`Storage` wraps `Arc<dyn ObjectStore>`. Keys are `households/{household_id}/{sha256}`, so the
same content uploaded twice in a household shares one blob. A `files` row records the key,
size, MIME type and original name. A blob is deleted when its last document is deleted.

## Schema
- `folders(id, household_id, parent_id, name)` is a tree. Deleting a folder moves its documents
  and child folders to the parent.
- `documents` has these columns:
  - `id`, `household_id`, `file_id`, `folder_id`
  - `title`, `kind`, `doc_date`, `notes`, `tags text[]`
  - `content_text`, `status`: `pending`, `indexed` or `failed`
  - `embedding vector` (no fixed dimensions) and `embed_model`
  - `created_by`, timestamps
  - `search tsvector`, a generated column that weights title A, tags B, notes C and content D,
    using the `simple` config because content mixes French and English
- Indexes: GIN on `search` and `tags`, and a trigram index on `title`.

## Indexing job
`document.index {document_id}` runs these steps:
1. Load the blob.
2. Extract text:
   - PDF: `pdf-extract`, capped at 200k characters.
   - `text/*`: the file itself.
   - Images: when AI is ready, `extract` with a schema
     `{text, title, tags[], date, kind}`.
3. For a PDF whose text is short (under 50 characters) when AI is on, call `extract` on the PDF.
4. Fill in title, tags and date only where the user left them empty. The title is replaced only
   while it still equals the file name.
5. Embed the title, tags and the first 8k characters of text when an embedder exists. An embedder
   failure is logged and does not fail the job.

## Search
`q` present:
- **Text:** a ranked list from `websearch_to_tsquery('simple', q)` ∪ `title % q`, top 50.
- **Vector:** when the embedder answers, the top 50 by cosine distance among rows with the same
  `embed_model`.
- **Merge:** RRF with k=60, then page.

`q` absent: ordered by `coalesce(doc_date, created_at)` descending.

The `folder_id`, `tag` and `kind` filters apply in every case.

## Upload limits
`HOMY_MAX_UPLOAD_MB` (default 50) applies through `DefaultBodyLimit` on the upload route only.
