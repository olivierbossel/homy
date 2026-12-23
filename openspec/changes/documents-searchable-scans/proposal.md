## Why
Homy reads the text of every scan, from the Scan button, chat photos and albums, but the PDF it
keeps is only pictures. Once downloaded, shared or opened in Preview, Acrobat or a phone, its
text can't be searched, selected or copied.

## What Changes
- **A text layer on Homy's scans.** When the local OCR reads a scan Homy made, the PDF is
  rebuilt: the same page images, plus the lines read on each page as invisible text laid over
  where they are printed. PDF viewers can then search, select and copy it. The document's file
  is swapped for the new one.
- **Homy's scans are marked.** Their PDF names "Homy scan" as its producer. Only those PDFs are
  rebuilt; PDFs from anywhere else are never changed.
- **Files from an imported storage folder stay as they are**, since they are the member's own
  files.
- **The reader uses the layer.** Read again, the scan's text comes from the layer, without OCR.
- Text is written in WinAnsi (Latin-1 plus € and typographic quotes and dashes), which covers
  FR, DE, EN and IT. Other characters become `?` in the layer only; Homy's own copy of the text
  is unchanged.

## Non-goals
A text layer from an AI provider's transcription (it gives no positions). Changing PDFs Homy
didn't make. Fonts beyond WinAnsi.

## Impact
- Server:
  - `scan::pdf`: text layer, producer mark, `parse` and `is_scan`
  - `reader`: OCR lines with their boxes, `Reading.searchable`
  - `documents::index`: swaps the file
- Tests:
  - unit tests in `scan::pdf`
  - `documents_ocr.rs` with the real OCR models (`HOMY_TEST_OCR_DIR`)
