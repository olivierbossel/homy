## Decisions
- **ThumbHash rather than BlurHash:** smaller for the same detail, keeps the aspect ratio, and its authors publish both the Rust and the JavaScript side.
- **Made on the server, from the thumbnail:** one place for all photos, whatever added them (app, phone, storage). Videos use their poster. When a file changes on its storage, the hash goes with the old thumbnail.
- **Sent as base64 with the photo:** no request of its own, so the blur is there with the list.
- **Backfill at start, not a job:** thumbnails are small, so one pass in the background is enough. It reads one at a time; what can't be read is tried again at the next start.
- **The blur is a background, not an `img`:** the only image in a tile is still the photo. It goes once the photo has faded in, so it never shows through a transparent PNG.
