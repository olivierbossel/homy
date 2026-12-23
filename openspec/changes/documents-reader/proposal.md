## Why
Documents should be easy to store and quick to find. Today, the text in scans and photos is read
only by a cloud or Ollama AI, so a household without AI can't search them. The Inbox and Documents
each have their own reader. Search ranks whole documents by one vector of their first 8,000
characters, and it never shows where a word was found. The assistant can list documents, but it
can't read them.

## What Changes
- **Local OCR**: a PaddleOCR model (Latin script: French, German, Italian, English…) that the
  installation admin downloads. A new AI capability, `document_text` ("Text in scans"), chooses
  local OCR, a provider or off. Scanned PDFs are rendered to images with `pdftoppm`.
- **One reader** for the Inbox, chats and Documents. It runs in order: HEIC to JPEG, then the
  QR-bill, then the PDF text layer or OCR, then AI classification. The AI gets the text when there
  is enough of it, and the file otherwise. It now also names the issuer and reuses the household's
  tags. What it found is kept on the document (`reading`).
- **Passages**: each document's text is cut into passages of about 1,000 characters, page by page,
  and each passage is embedded. Search matches words and meaning across every passage. Each result
  shows the passage that matched, with its page. Existing documents are cut into passages in the
  background, without any AI reading.
- **Tags**: rename, merge and remove a tag across documents, from a tag manager.
- **Assistant**: `search_documents` returns passages. New `read_document` reads a document or one
  of its pages, and the write tool `update_document` renames, tags or moves a document.
- **Runtime**: local models always run on the CPU. By default ort sent them to CoreML on a Mac,
  whose reduced precision misread OCR.

## Non-goals
Handwriting, scripts other than Latin, a text layer inside PDFs, automatic folders (part
`documents-organize`), entries in other apps (`documents-entries`), the scanner
(`documents-scan`).

## Capabilities
### Modified Capabilities
- `documents`: local reading, passages and snippets, tag management.
- `inbox`: the shared reader.
- `ai`: the `document_text` capability.
- `assistant`: reading documents.

## Impact
- Migration `0035_documents_reader`: `document_chunks`, `documents.reading`, the capability check.
  The per-document embedding columns are removed, and a reindex job is queued for each existing
  document.
- `homy-models`: `ocr.rs`, a catalog entry, `imageproc`, CPU-only sessions.
- `homy-core`: `reader.rs`, `documents/chunks.rs`. The Inbox uses the reader.
- API: `PATCH`/`DELETE /tags/{tag}`. `Document` gains `snippet` and `page`.
- Docker: `poppler-utils`.
