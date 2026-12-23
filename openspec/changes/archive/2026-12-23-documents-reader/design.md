## Context
There were two readers (`inbox::read_with_ai`, `documents::index`), both of them AI only, and one
embedding per document. Local models already run through `homy-models` (ONNX Runtime, a checked
catalog, downloads by the installation admin).

## Decisions
- **PaddleOCR PP-OCRv5** (server detector + Latin mobile recogniser, Apache-2.0, ~96 MB) in ONNX, run
  on the existing `ort` runtime rather than tesseract (a system dependency, weaker on photos) or
  `ocrs` (English-trained, weak on accents). Pinned to a Hugging Face revision with SHA-256.
- **Pipeline**: the DB detector runs on the page scaled to at most 1,600 px. Regions become rotated
  boxes (`imageproc` min-area rectangle, grown back by the unclip ratio 1.5). Each line is cut out of
  the full-size image along its box, at height 48, and read by the recogniser with CTC greedy
  decoding. Lines are grouped into rows by their vertical centre. A 4° tilted photo reads exactly.
- **CPU only**: `ort` rc.15 sets the `MaxEfficiency` device policy, which runs on CoreML on macOS
  (fp16). The recogniser then garbled text, while Python ORT on the CPU read it correctly from the
  same input. `PreferCPU` gives the same results in development and on Linux servers.
- **`document_text` capability** with sources local, default, provider and off. It defaults to the
  server default, so behaviour is unchanged until an admin picks a local model. Classification
  stays under `chat`. With enough local text, only the text goes to the AI (cheaper, nothing sent
  but text). An image with little text still goes as a file, to recognise photos.
- **Passages**: about 1,000 characters with 150 of overlap, cut at a paragraph, then a sentence,
  then a space. They are kept per page for PDFs. The embedding input is `title + passage`. Search
  merges the document-level full-text/trigram ranking with the passages' nearest vectors (RRF, as
  before). The snippet is the best `ts_headline` passage, else the nearest passage. pgvector
  without fixed dimensions has no ANN index; a household's passages are scanned (fine at
  household scale).
- **Backfill** reuses the `document.index` job with `reindex: true`: it rebuilds passages from the
  stored text, with no file reading and no AI cost. There is no new job kind.
- **Inbox without AI** still has no extraction: the document is read again (OCR included) once it
  is filed.

## Risks
- OCR quality on poor photos. Mitigated by the AI fallback (`document_text` = provider), and the
  scanner later (`documents-scan`).
- Debug-build OCR takes a few seconds per page. Release builds take well under a second.
