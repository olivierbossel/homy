## Decisions
- **Tables** `photos`, `albums`, `album_photos` with the same `owner_id` space model as documents.
  A photo keeps its original `files` row and gets a derived thumbnail row.
- **Thumbnails outside the quota**: `files::store_derived` skips the quota check so a full space
  never leaves a photo without a thumbnail; originals still count.
- **Image work in `spawn_blocking`** with the `image` crate (already used for QR bills) and
  `kamadak-exif`. A file that does not decode marks the photo `failed` without retrying; storage
  errors retry through the job queue.
- **Dates**: EXIF has local time; we use `OffsetTimeOriginal` when present, else the uploader's
  time zone preference, else UTC. The timeline sorts by `coalesce(taken_at, created_at)`.
- **Albums** count and pick their cover among the photos the viewer can see, so a Family album
  never reveals how many private photos it holds.
- **Thumbnail endpoint** serves the original until the thumbnail exists, so the grid never has holes.

## Risks
- Large originals are decoded in memory; uploads are capped by `HOMY_MAX_UPLOAD_MB`.
