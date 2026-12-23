## 1. Server
- [x] 1.1 `documents::scans::photos_to_pdf`: a page per photo, only when every photo has a page
- [x] 1.2 `channels::Content::Album`; an album of pages becomes one scanned PDF, other albums one item per photo; `Outcome.watch` is a list
- [x] 1.3 Telegram: group updates by `media_group_id`, wait for the rest of an album cut at the end of a batch

## 2. Tests
- [x] 2.1 Integration (`channels.rs`): an album cut across two batches becomes one 2-page PDF with the caption as note and one reply; photos without a page stay one item each; the offset moves past them
- [x] 2.2 e2e (`telegram-albums.spec.ts`): an album of pages arrives as one scan in the Inbox; an album without pages as one item per photo
