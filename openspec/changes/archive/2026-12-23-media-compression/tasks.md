## 1. Server
- [x] 1.1 Migration 0039: photos `original_sha256`, `original_size`, `compression`
- [x] 1.2 `compress`: settings, validation, encoder detection, image and video re-encoding, tests
- [x] 1.3 `PhotoSettings.compression`, validated
- [x] 1.4 `photo.compress` after upload processing, replacing the file when smaller
- [x] 1.5 Device dedupe on `original_sha256`
- [x] 1.6 `photos.compress` library run, status and estimate; Activity kinds
- [x] 1.7 Routes for status, estimate and run (owner and admins); integration test

## 2. App
- [x] 2.1 Core hooks `usePhotoCompression`, `useEstimateCompression`, `useCompressLibrary`
- [x] 2.2 Storage group in the household's Photos settings, unavailable encoders shown
- [x] 2.3 Library card: waiting, estimate, confirm, running, saved
- [x] 2.4 EN and FR strings, Activity kind labels

## 3. Checks
- [x] 3.1 e2e: owner compresses the library; member read-only
- [x] 3.2 Docs: ffmpeg encoders in `docs/self-hosting.md`
