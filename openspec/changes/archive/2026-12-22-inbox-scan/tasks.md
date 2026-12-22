## 1. Server
- [x] 1.1 `files::store` shared by documents and inbox; blob GC checks inbox references
- [x] 1.2 Migration `0005_inbox.sql`
- [x] 1.3 `homy-core::inbox`: receive, process job, list/get, file as document, dismiss, retry, delete
- [x] 1.4 Routes and worker handler

## 2. App
- [x] 2.1 Hooks in `packages/core`
- [x] 2.2 Inbox module: queue, preview + fields, file/dismiss, upload/camera; Today "To review"

## 3. Tests
- [x] 3.1 Receive, AI-off review, auto-file with a mock provider, file as document, dismiss/retry/delete, isolation
