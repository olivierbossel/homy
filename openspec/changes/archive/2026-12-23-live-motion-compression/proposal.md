## Why
Compressed storage left a Live Photo's motion clip as it was, and the motion is usually most of a
Live Photo's size.

## What Changes
- Compressing a Live Photo (the library run, a new photo, or the Compress action) also compresses
  its motion with the household's video settings, when it gets smaller.
- An H.264 motion plays as is: its separate playable copy is deleted. An HEVC motion gets a new
  playable copy when the household makes them.
- The motion's original hash is kept, so a phone sending it again is told the photo has it.
- The bytes saved on the motion count in "saved" on the compression status.

## Impact
- Server: `photos/compression.rs`, `photos/devices.rs` (`find_content`).
- Tests: `tests/videos.rs`, e2e `photo-live-compression.spec.ts`.
