## Decisions
- **Grouping in the poller.** `poll_once` splits a batch into runs of updates with the same chat
  and `media_group_id`. Telegram delivers an album's messages one after the other, so a run is the
  whole album. When the batch ends inside an album, up to three short `getUpdates` calls (1 s
  each) fetch the rest. The stored offset moves past a whole group before it is handled, as it did
  for single updates.
- **A page in every photo.** The single-photo path decides from the AI reading whether a photo is
  paperwork. An album is decided before any reading, so it needs a signal that costs nothing: the
  page outline the scanner already detects. If one photo has no page, the album goes through photo
  by photo, and the Inbox reads each one as before. A single chat photo can still become a scan on
  its own there.
- **Where the PDF is made.** It is made in `channels` before `inbox::receive`, from the same
  `scans::pdf` the Scan button uses. The Inbox then reads it like any PDF without a text layer
  (OCR, then AI).
