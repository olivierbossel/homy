## Context
Phones send large files (videos up to `HOMY_MAX_VIDEO_MB`) over networks that drop, often in the
background where iOS and Android cut the app short. They need to know what Homy already has before
sending anything, and must never free a photo that isn't safely stored.

## Decisions
- **Uploads apart from what takes them.** `/uploads` only receives bytes; the endpoint that takes
  an upload decides what it becomes. Chunks are appended to `HOMY_DATA_DIR/uploads/<id>` under a
  row lock, at the recorded offset only: a chunk at another offset gets 409 with the offset in the
  message, and a chunk sent again after a lost answer (its end already received) is accepted
  without writing it twice. Taking an upload checks size and SHA-256, then deletes it either way.
  Unfinished uploads expire after 24 hours; the storage schedule (every 10 minutes) removes them.
  We chose this over tus because the phone only needs offset, resume and checksum; it keeps the
  native code small.
- **Rules on the server.** A phone sends its folder id with each asset and Homy applies that
  folder's rule (album, space, pattern), so the desktop app can show and later edit them, and a
  reinstalled app gets them back. `PUT /devices/{id}/folders` replaces the list in order.
- **The asset map** (`device_assets`, keyed by device, local id and version `original`, `edited`
  or `motion`) holds the SHA-256, size, the file and the photo or Inbox item. `file_id` turns NULL
  when the copy on Homy is deleted: the check then answers `deleted`, so the phone neither sends it
  again nor frees it.
- **Dedupe by content** across the photos the member can see (`files.sha256`, the still or a Live
  Photo's video). A match counts as backed up for this phone and is recorded, so a second phone or
  a photo uploaded by hand is never copied twice. A private photo of someone else isn't a match.
- **Smart sorting** follows what the phone says (`sort`: `photo`, `screenshot`, `document`): the
  platforms flag screenshots; documents come from on-device detection now and from photo analysis
  later. Screenshots go to the member's private Screenshots album; documents to the Inbox, where
  they're read like any scan. With smart sorting off, both are photos like any other.
- **Free up space** lists local ids whose every recorded version still has its file, oldest first,
  optionally taken before a date. After deleting them (which the phone's system confirms), the
  phone forgets them.
- **Privacy.** Every device query filters on the member (`user_id`) as well as the household; a
  member never sees another's device, even as owner. Devices and uploads refuse guests.

## Risks
- A changed edited version is sent as a new photo; the older edit stays. Replacing it in place
  can come later.
- Uploads are read whole into memory when taken, like other uploads; within `HOMY_MAX_VIDEO_MB`.
