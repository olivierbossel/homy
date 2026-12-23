## Decisions
- **Checked once, by a flag.** An unmarked scan can't be told apart by SQL, so every PDF document
  is opened once and `text_layer_checked` records that. Documents swapped while they are indexed
  are marked at once. Others are found by the job: one with a layer costs one read and no OCR.
- **Nothing checked without the local OCR.** The job leaves documents unchecked while Documents
  is off or the OCR isn't local, so turning the OCR on later still covers them.
- **Only the file changes.** The job uses the reader with `classify: false` and reuses
  `searchable_scan`, which swaps only if the document still points at the same file. The text
  Homy searches came from the first reading and stays.
- **Recognising older scans.** The layout Homy wrote is narrow:
  - a fixed header and catalog;
  - `/Im0 Do Q` drawing;
  - no `/Font` or `/Producer`;
  - a trailer without `/Info`;
  - one DCT image per counted page.

  A PDF from elsewhere doesn't match all of these.
