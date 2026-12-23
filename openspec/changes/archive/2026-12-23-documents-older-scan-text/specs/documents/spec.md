## ADDED Requirements

### Requirement: Text layers for stored scans
Scans Homy made that have no text layer SHALL get one in the background once the household reads
documents with the local OCR, including scans made before Homy marked its PDFs. Each PDF
document SHALL be checked once. Only the file SHALL change; PDFs Homy didn't make, and files of
imported storage folders, SHALL stay as they are.

#### Scenario: Turning the local OCR on
- **WHEN** a household that stored scans without the local OCR chooses it for reading documents
- **THEN** those scans get their text layer in the background, and a PDF from another app stays unchanged
