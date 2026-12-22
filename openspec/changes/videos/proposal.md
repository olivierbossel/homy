## Why
A phone's camera roll is photos, Live Photos and videos. Phone backup (a later change) must keep
all three, and Photos must show and play them in every browser, including iPhone HEVC videos that
most browsers can't play.

## What Changes
- Photos accepts MP4, MOV, M4V, WebM and 3GP videos, up to `HOMY_MAX_VIDEO_MB` (1 GB by default;
  images keep `HOMY_MAX_UPLOAD_MB`). Videos appear in the timeline with a play badge and their
  length.
- A video's processing (with ffmpeg):
  - reads its length, size and capture date;
  - makes a poster frame, which becomes its thumbnail;
  - makes a browser-friendly H.264 MP4 copy when the original isn't one (HEVC is transcoded;
    H.264 in a QuickTime file is remuxed).
  Without ffmpeg, videos are still kept and downloadable, and the page says why they have no
  poster.
- Live Photos: `POST /photos/{id}/motion` adds the motion video to a still. Uploading
  `IMG_1234.HEIC` with `IMG_1234.MOV` in the app pairs them. The lightbox plays the motion on
  hover, press or the Live button.
- Playback: `POST /photos/{id}/stream` returns a signed link, valid for 6 hours, that a `<video>`
  element plays without a session. `GET /photos/{id}/video` answers byte ranges (206/416).
- On connected storages, a Live Photo's motion sits next to its still. Posters and playable
  copies go with the thumbnails.
- ffmpeg is added to the Docker image and CI; `GET /photos/support` says whether it is installed.

## Impact
- Migration `0030_videos.sql`: `photos.kind`, `duration_ms`, `motion_file_id`, `video_file_id`.
- Server:
  - `homy-core/src/video.rs` (new);
  - `apps/photos/mod.rs`, `files.rs` (range reads), `storage/{place,layout,import}.rs`,
    `files_view.rs`, `secret.rs` (link signing), `error.rs` (416);
  - every query that lists a photo's files;
  - the photo routes and config.
- Client: video and Live Photo hooks, upload pairing, badges, the player.
- Ops: Dockerfile, CI, `docs/self-hosting.md`.
