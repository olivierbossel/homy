## 1. Server
- [x] 1.1 Migration: `kind`, `duration_ms`, `motion_file_id`, `video_file_id`
- [x] 1.2 `video.rs`: ffprobe, poster, remux or transcode, availability check
- [x] 1.3 Video and motion processing in the thumbnail job; Live Photo motion upload
- [x] 1.4 Signed stream links and range responses (206/416), `GET /photos/support`
- [x] 1.5 Motion and copies in every list of a photo's files; storage layout and Files view
- [x] 1.6 `HOMY_MAX_VIDEO_MB`; imports take videos

## 2. Client
- [x] 2.1 Video types, Live Photo pairing, durations, stream link and support hooks
- [x] 2.2 Play badge and length, Live badge, player, Live Photo with hover/press/button
- [x] 2.3 Notice without ffmpeg; EN/FR strings

## 3. Ops and docs
- [x] 3.1 ffmpeg in the Docker image and CI
- [x] 3.2 `docs/self-hosting.md`: Videos section, `HOMY_MAX_VIDEO_MB`, proxy body size

## 4. Tests
- [x] 4.1 Unit: probe parsing, playback choice, a real HEVC clip; client pairing and durations
- [x] 4.2 Integration: poster and ranges, links, HEVC copy, privacy, Live Photo on a storage
- [x] 4.3 E2E: add a video and a Live Photo, stream in ranges
