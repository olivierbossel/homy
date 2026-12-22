## Context
Photos made thumbnails with the `image` crate and HEIC previews with `heif-convert` run as a
subprocess. Files are read whole (`files::content`), but storages offer `get_range`. Auth is a
bearer header only.

## Decisions
- **ffmpeg as a subprocess** (`video.rs`), like `heif-convert`: no native bindings to build. It
  is checked once (`available()`); without it, videos are ready without a poster.
- **One row per item.** `photos.kind` is `photo`, `video` or `live`. A video's poster is stored as
  `preview_file_id` (its "view" image) and its thumbnail as usual. `video_file_id` is the copy
  browsers play: the video's own, or a Live Photo motion's. Every query listing a photo's files
  now includes `motion_file_id` and `video_file_id`, so moves, approvals, member removal and
  deletion carry them too.
- **Playable or not, by codec and extension.** ffprobe names MP4 and QuickTime files alike
  (`mov,mp4,…`), so the extension decides. H.264, VP8, VP9 and AV1 in MP4 or WebM play as they
  are; H.264 in a MOV is remuxed into MP4 (`-c copy`, quick); anything else (HEVC) is transcoded to
  H.264 (CRF 23, veryfast, at most 1920 px on the longest side), with `+faststart` for streaming.
- **Signed stream links.** A `<video>` element can't send the session's header. So an
  authenticated `POST /photos/{id}/stream` checks visibility and returns
  `/api/photos/{id}/video?h=&e=&s=`, an HMAC-SHA256 under the server key that expires after 6
  hours. The link isn't tied to a member: anyone holding it can play that one video until it
  expires, as with presigned storage URLs.
- **Ranges.** `bytes=a-b` and `bytes=a-` are answered with 206, up to 8 MiB per response.
  Requests without a range get the whole file. Ranges past the end get 416 with
  `Content-Range: bytes */size`. Encrypted files are decrypted whole and then sliced; chunked
  decryption can come later.
- **Live Photo pairing** happens in the app: an image and a video with the same name stem. The
  motion is added after the still is uploaded. Phone backup will call the same endpoint.
- **Size limits.** Video uploads may reach `HOMY_MAX_VIDEO_MB`; other files in the same form are
  still capped at `HOMY_MAX_UPLOAD_MB`. Uploads are still read into memory; resumable uploads to
  disk come with phone backup.

## Risks
- Transcoding a long HEVC video takes minutes of CPU in the job worker. Jobs already run in the
  background with retries; a later change could cap concurrency for videos.
- Playwright's Chromium has no H.264 decoder, so the e2e test checks the stream link and ranges,
  not playback itself.
