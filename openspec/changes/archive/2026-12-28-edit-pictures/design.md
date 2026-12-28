## Decisions
- **The app sends a recipe, the server applies it.** A phone would hand back a picture of its screen's size
  without date or place. The server edits the full-size file and keeps its EXIF. The preview uses CSS filters
  and transforms with the same order and formulas (`image-edit.ts`, `image_edit.rs`).
- **Straightening zooms in** until no empty corner is left, and keeps the shape of the picture.
- **Formats:** PNG and WebP stay what they are; JPEG and HEIC become JPEG at quality 92.
- **Phones know a photo by the first file they sent:** `original_sha256` is kept at the first edit, and
  `device_assets` follow to the new file. The original stays as a version for as long as the photo exists,
  since a phone may have freed its copy.
- **An edited photo isn't compressed afterwards**, which would lose quality once more.
- **The address of a photo's picture carries its file** (`?v=`), so a browser that keeps thumbnails shows the
  edit at once.
- **The owner of a photo is `photos.created_by`**, not the household's owner or admins. A crop may hide
  something, so its versions are for that member alone.

## Not included
Videos, filters and drawing on pictures.
