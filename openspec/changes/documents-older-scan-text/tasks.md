## 1. Server
- [x] 1.1 Migration `0042_documents_text_layers`: `documents.text_layer_checked`
- [x] 1.2 `scan::pdf::parse` takes Homy's unmarked scans; the page count must match the images
- [x] 1.3 `documents::text_layers`: a job checks each PDF once, only with Documents on and the local OCR; it swaps scans without text; files of imported folders are left alone
- [x] 1.4 Queued at start, on choosing the local OCR, and when the chosen OCR model is ready; worker handler; Activity kind

## 2. App
- [x] 2.1 Activity label (EN/FR)

## 3. Tests
- [x] 3.1 Unit: unmarked scans are recognised and come back marked; a missing page isn't taken for a scan
- [x] 3.2 Integration (`documents_ocr.rs`, real models): an older scan stored while nothing read text gets its layer once the local OCR is chosen; a PDF from elsewhere stays; every PDF is checked and nothing more is queued
