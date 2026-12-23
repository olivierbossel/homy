## Why
Photos and videos from phones are large, and a household's disk or storage fills up. The owner
wants to choose whether Homy keeps originals or stores photos and videos compressed, and how: the
format, quality, size and what metadata stays.

## What Changes
- A Storage group in the household's Photos settings: keep originals (default) or store
  compressed; photos as JPEG, WebP or AVIF with a quality, a longest side and which EXIF details
  stay; videos as H.264 or H.265 with a quality (CRF), a largest size and the sound's bitrate.
  Choices the server's ffmpeg can't make are shown as unavailable and refused.
- With compression on, each new photo or video is re-encoded in the background
  (`photo.compress`). The compressed file **replaces** the original, only when it is smaller.
- Photos remember the original's hash and size, so phones don't back up the same photos again.
- The owner sees how much of the library is still original, gets an estimate of the space it would
  save, and compresses it on demand (`photos.compress`, followed on the Activity page). Not
  reversible: the app asks to confirm.
- **BREAKING (data):** with compression on, originals are deleted after compression.

## Capabilities
### New Capabilities
_None._

### Modified Capabilities
- `photos`: compressed storage, the library run and keeping phone dedupe working.

## Impact
- Migration `0039_media_compression.sql` (photos `original_sha256`, `original_size`,
  `compression`).
- `homy-core`: `compress` (encoders, image and video re-encoding) and `apps/photos/compression`
  (jobs, status, estimate); `PhotoSettings.compression`; device dedupe; Activity kinds.
- Routes `GET /photos/compression`, `POST /photos/compression/estimate`,
  `POST /photos/compression/run` (owner and admins).
- App: the Storage group and the library card in the Photos settings sheet; EN and FR strings.
- Docs: `docs/self-hosting.md` on the ffmpeg encoders.
