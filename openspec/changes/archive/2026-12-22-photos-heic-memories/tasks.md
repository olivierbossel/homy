## 1. Server
- [x] 1.1 `heif::to_jpeg` with `heif-convert` / `sips`; HEIC/HEIF accepted by Photos
- [x] 1.2 Migration `0021_photo_previews.sql`; preview made by the thumbnail job; renditions
- [x] 1.3 Previews follow moves, approvals and deletes; stand-ins sent with `no-store`
- [x] 1.4 Inbox reads HEIC as JPEG
- [x] 1.5 `GET /photos/on-this-day`
- [x] 1.6 Unit and integration tests; Dockerfile and CI install `heif-convert`

## 2. App
- [x] 2.1 HEIC in the photo picker and drop zone; Download fetches the original
- [x] 2.2 Today Photos card: "On this day" by years ago, else latest photos; EN/FR strings

## 3. Tests
- [x] 3.1 E2E (`e2e/tests/photos.spec.ts`): HEIC upload, view and download; On this day on Today
