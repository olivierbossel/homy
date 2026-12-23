## Context
Photos stores each upload as it came (`files` row + blob through `files::store`), with a JPEG
preview for HEIC and an H.264 copy for HEVC videos. Settings live in `app_settings` (`photos`).
The worker runs `homy_jobs`; the Activity page lists job kinds.

## Goals / Non-Goals
**Goals:** the owner picks originals or compression and its parameters; new uploads and, on
demand, the existing library are compressed; phones keep recognising what they backed up.

**Non-Goals:** keeping originals alongside compressed copies; re-compressing photos already
compressed when the settings change; compressing a Live Photo's motion clip.

## Decisions
- **Replace, don't keep both.** The owner chose to replace originals. A compressed file is kept
  only when smaller than the original; otherwise the photo is marked `{kept: "larger"}` and stays.
  An encoding error marks `{kept: "error"}` so the library run doesn't retry it forever.
- **Encoders.** JPEG goes through the `image` crate (Lanczos resize, EXIF written back with
  kamadak-exif, the GPS fields dropped for "no location"). WebP and AVIF go through ffmpeg
  (`libwebp`; `libsvtav1` or `libaom-av1`), since the `image` crate's WebP encoder is lossless only;
  they keep no EXIF. Videos go through ffmpeg (`libx264`/`libx265` tagged `hvc1`, AAC,
  `-map_metadata 0`, `+faststart`). Available encoders are read once from
  `ffmpeg -hide_banner -encoders`; settings that need a missing one are refused (400).
- **What follows the new file.** The photo points at the new file, its width and height are
  updated, a JPEG still drops its preview (the file is the preview), an H.264 video drops its copy,
  and an HEVC result gets a playable copy when video conversion is on. `device_assets` move to the
  new file, the old files are released through the storage delete job, and the album layout is
  redone.
- **Dedupe.** `original_sha256` and `original_size` are set with `coalesce`, so they always describe
  the very first upload. Device lookup matches `files.sha256` or `photos.original_sha256`.
- **Library run.** `photos.compress` takes batches of 10 photos never compressed and queues
  `photo.compress` for each, re-queuing itself until none are left, like the analysis backfill.
- **Estimate.** Encode 5 random waiting photos and the smallest waiting video with the given
  settings (not saved), and extrapolate the ratio to the waiting bytes.

## Risks / Trade-offs
- Irreversible loss of originals → off by default, a confirm dialog for the library, a file
  larger after compression is never swapped in.
- CPU cost on small servers → work runs in the background job queue, can be paused from Activity.
- WebP/AVIF lose EXIF → said in the docs; JPEG is the default.
