## 1. Server
- [x] 1.1 `scan::pdf`: invisible text per page (WinAnsi, Helvetica, stretched to each line's box), the "Homy scan" producer, `parse` and `is_scan`
- [x] 1.2 Reader: keep the OCR lines with their boxes; a Homy scan read by the local OCR comes back as `Reading.searchable`
- [x] 1.3 `documents::index`: swap the file for the searchable scan (not for imported files), release the old one, place it again

## 2. Tests
- [x] 2.1 Unit: the layer's text is extracted (accents, €, quotes); a scan's pages read back unchanged; other PDFs aren't scans
- [x] 2.2 Integration (`documents_ocr.rs`, real models): a scan's downloaded PDF holds what was read; the old file is gone; reading again keeps the file
- [x] 2.3 e2e: the scan, Inbox and Telegram album specs still pass (e2e has no OCR model, so no layer there)
