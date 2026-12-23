## Why
iOS gives a background task about 30 seconds. The phone backup sends files in 8 MB chunks from the
app, so a large video started in the background stops as soon as iOS suspends the app, and it only
moves again the next time the app runs. iOS can carry an upload on its own through a background
URLSession, even after the app is suspended or closed, but such an upload is one request built from
a file: it can't be a series of chunks.

## What Changes
- The server gets `PUT /api/uploads/{id}/rest`: the rest of a resumable upload in one streamed
  request, from `Upload-Offset` to the end. It saves progress as it goes, so a cut request resumes
  from what arrived.
- The iOS plugin hands the rest of any file bigger than one chunk to a background URLSession. iOS
  carries on with it while the app is suspended and relaunches the app when it ends. The plugin then
  reads the upload's offset and finishes the asset as before.
- Small files and Android keep the chunked path.

## Impact
- Server: `homy-core/src/uploads.rs`, `homy-api/src/routes/uploads.rs`; the API client.
- iOS plugin: `BackgroundUploads.swift` (new), `Api.swift`, `Engine.swift`, `HomyPhotosPlugin.swift`.
- `docs/mobile.md`; e2e fake phone (`e2e/tests/phone.ts`).
