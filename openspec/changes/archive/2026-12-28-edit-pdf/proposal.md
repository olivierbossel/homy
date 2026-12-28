## Why
Signing a contract or a school form means printing it, or another app and another company that reads it.
Scans come with pages upside down, in the wrong order, or that shouldn't be shared.

## What Changes
- PDFs of Files and Documents get an editor. Pages: put in order, turn, delete, add from a PDF or a picture,
  save some as a new PDF. On the pages: sign, text, date, tick, cross, highlight, draw, and form fields.
- Members keep up to 5 signatures, which only they see.
- Deleted pages leave the file, with everything they held.
- A PDF with a certified signature warns before a change breaks it, and offers a copy.

## Impact
- Specs: `files`, `documents`.
- Code: `apps/homy/src/components/editor/pdf-editor.tsx` and `editor/pdf/`; table `signatures`,
  `homy-core/src/signatures.rs`, `/me/signatures`; `packages/core/src/hooks/signatures.ts`.
- New packages: `pdfjs-dist` (shows PDFs), `@cantoo/pdf-lib` (writes them), loaded when the editor opens.
- Uses the versions of `edit-text-files`.
