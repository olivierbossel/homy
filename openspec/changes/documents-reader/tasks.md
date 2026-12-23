## 1. Server
- [x] 1.1 `homy-models`: PaddleOCR pipeline (`ocr.rs`), `Ocr` capability, catalog entry, CPU-only sessions
- [x] 1.2 Migration `0035_documents_reader`: `document_chunks`, `documents.reading`, `document_text` capability, reindex backfill
- [x] 1.3 `reader.rs`: one reader (HEIC, QR-bill, text layer, local OCR, `pdftoppm`, AI classification with known tags, issuer)
- [x] 1.4 Inbox and Documents use the reader; passages with embeddings; search on passages with snippets and pages
- [x] 1.5 Tag rename/merge/delete; routes and OpenAPI
- [x] 1.6 Assistant: passages in `search_documents`, `read_document`, `update_document`
- [x] 1.7 Docker `poppler-utils`; self-hosting docs

## 2. App
- [x] 2.1 Hooks and strings (EN/FR): tag hooks, snippet highlighting, "Text in scans" in Settings → AI
- [x] 2.2 Snippets in search results, tag manager

## 3. Tests
- [x] 3.1 Unit tests: OCR post-processing, chunking, QR overlay, snippet highlighting
- [x] 3.2 Integration tests: passages and snippets, pages, privacy, tags, reindex; real OCR (with `HOMY_TEST_OCR_DIR`)
- [x] 3.3 e2e (`e2e/tests/documents.spec.ts`): search a passage, private documents, tag manager
