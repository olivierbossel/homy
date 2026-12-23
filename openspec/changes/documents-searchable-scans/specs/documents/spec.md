## ADDED Requirements

### Requirement: Searchable scans
When the local OCR reads a PDF that Homy scanned, the document's file SHALL be replaced by the
same pages with the text read on them laid invisibly over each page, so other PDF viewers can
search and select it. PDFs Homy didn't make, and files of imported storage folders, SHALL never be
changed.

#### Scenario: A scanned invoice downloaded
- **WHEN** a member scans an invoice with the local OCR on, and downloads it once it is read
- **THEN** searching the PDF in a viewer finds its amount

#### Scenario: A PDF from elsewhere
- **WHEN** a member uploads a PDF without text that another app made
- **THEN** Homy reads it, and the file stays exactly as uploaded
