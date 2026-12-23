## 1. Server
- [x] 1.1 `uploads::append_stream` with progress saved every 16 MB and on end or failure
- [x] 1.2 `PUT /uploads/{id}/rest` without a body limit; regenerate the API client
- [x] 1.3 Integration test: one request, wrong offset, cut and resume, too many bytes

## 2. iOS
- [x] 2.1 `BackgroundUploads`: background session, tasks keyed by upload, relaunch handler
- [x] 2.2 Engine hands the rest of large files to it and reads the offset back
- [x] 2.3 Build for iOS

## 3. Docs and e2e
- [x] 3.1 `docs/mobile.md` and the device checklist
- [x] 3.2 The fake iPhone sends its second part through `/rest`
