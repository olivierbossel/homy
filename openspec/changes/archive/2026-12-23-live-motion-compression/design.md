## Decisions
- The motion is compressed after the still, whatever happened to the still (smaller or kept), and a
  failure on the motion only logs: the still's result stands.
- No migration: the motion's original hash goes into the photo's `compression` record
  (`motion_sha256`), which `find_content` matches for the motion file.
- Without ffmpeg the motion is left as it is, like videos.
