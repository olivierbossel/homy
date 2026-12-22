## Why
iPhones save photos as HEIC. Photos refused them, the Inbox could not read them, and most
browsers can't show them. Old photos also sit unseen in the timeline; Today is the natural place
to bring them back.

## What Changes
- Photos takes HEIC/HEIF (by type, or by extension when the browser gives none). The thumbnail
  job converts it with libheif's `heif-convert` (macOS: `sips`) and stores a full-size JPEG
  preview; the timeline and lightbox show the JPEG, Download gives the original HEIC.
- The Inbox reads HEIC as the JPEG it converts to (AI and QR-bill reading), and can save it to
  Photos.
- Images still being processed are sent with `no-store`, so the browser doesn't keep the
  stand-in once the real thumbnail or preview exists.
- Small images are no longer enlarged into thumbnails.
- "On this day": `GET /photos/on-this-day` lists photos taken on today's date (in the member's
  time zone) in earlier years; Today's Photos card shows them by "N years ago", else the latest
  Family photos.
- The Docker image and CI install `heif-convert`.

## Non-goals
- HEIC encoding, Live Photos, videos.
- Notifications about memories.

## Impact
- Migration `0021_photo_previews.sql` (`photos.preview_file_id`); `homy-core/src/heif.rs`;
  photos service and routes; inbox; Dockerfile; CI.
- Client: `PHOTO_TYPES`, `PHOTO_ACCEPT`, `isPhotoFile`, `useDownloadPhoto`, `useOnThisDay`;
  Photos Today card; EN/FR strings.
