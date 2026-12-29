## Decisions
- **One kind of link.** Albums reuse `file_shares`, its tokens, passwords, approval and Settings → Links.
  Another table would double all of it.
- **The album through its creator's eyes.** Each request walks down from the shared album through the
  sub-albums the creator sees now, and every photo asked for is looked up there. Nothing is copied when
  the link is made, so photos added later show and photos taken out stop showing.
- **The path routes refuse album links.** They would serve the same photos with their location.
- **Location removal covers everything sent, and fails closed.** Pictures have their metadata rewritten,
  keeping the orientation; HEIC goes out as its JPEG preview; videos are copied by ffmpeg without
  metadata. What can't be cleaned isn't sent.
- **Visitors' photos aren't photos yet.** They live in `share_uploads` alone until accepted, so that no
  list, export, search or AI needs to know about them.
- **Limits.** 10 wrong passwords in 5 minutes for a link, 3 uploads at once, 500 files or 5 GB waiting.

## Trade-offs
- "View only" hides downloads, but what a browser shows can always be saved.
- Password tries are counted in memory: a restart starts the count again.
