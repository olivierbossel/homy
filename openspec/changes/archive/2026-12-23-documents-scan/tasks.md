## 1. Server
- [x] 1.1 `scan/`: outline detection, perspective straightening with true proportions, lighting and colour modes, PDF writer
- [x] 1.2 Migration `0038_document_scans`: `scans`, `scan_pages`
- [x] 1.3 `documents::scans`: sessions, pages (upright photos), corners/rotation/mode/order, previews, finish into a PDF document, expiry purge
- [x] 1.4 Routes under the Documents app; OpenAPI
- [x] 1.5 Inbox: photos of paperwork become scanned PDFs when Documents is on
- [x] 1.6 Android camera permission; iOS camera prompt

## 2. App
- [x] 2.1 Hooks and strings (EN/FR): scan session hooks, corner validation
- [x] 2.2 Scanner: camera or photos, page strip, corner editor, rotate, mode, reorder, remove, save; Scan button in Documents

## 3. Tests
- [x] 3.1 Unit tests: detection on a perspective photo fixture, proportions, enhancement, modes, PDF structure, corner validation (server and client)
- [x] 3.2 Integration tests: a scan session to a two-page PDF, privacy, app off, expiry; Inbox photos to PDFs; a scanned photo read by real OCR (with `HOMY_TEST_OCR_DIR`)
- [x] 3.3 e2e (`e2e/tests/document-scan.spec.ts`): scan two pages, fix one, save one PDF; discard a scan
