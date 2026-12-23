## Context
Documents already reads scanned PDFs (`pdftoppm` + local OCR, from `documents-reader`), and the
Inbox already receives chat photos. `image` is in `homy-core`, and `imageproc` is in
`homy-models`. The decision was one scan pipeline on the server, for the app and for chats alike.

## Decisions
- **Detection** runs on a copy 640 px on its longest side. Two masks are made: dilated Canny
  edges, and an Otsu threshold closed by a 3 px kernel. The top-level outer contours of each mask
  are reduced to their convex hull, simplified with Douglas–Peucker, and the biggest quadrilateral
  on the hull is chosen by brute force over a handful of points. A candidate must fill ≥ 90 % of
  its hull and cover 15–97 % of the photo; the biggest wins. Otherwise there is no outline and the
  whole photo is used (an already cropped page, a screenshot). The sides are moved 3.5 px inwards,
  because the outline follows the outer side of the thickened edges.
- **Proportions**: edge lengths understate the far side under perspective (an A4 page photographed
  at 30° came out square). Zhang & He's rectangle method recovers the true width/height from the
  corners with the focal length. The focal length itself can't be recovered reliably from one page
  (a tilt about one axis is degenerate), so a phone's usual focal length is assumed: 0.8 × the long
  side. On simulated A4 photos up to 40° of tilt, the result is within 2 %.
- **Straighten**: `imageproc` projective warp (bilinear), at the page's size in the photo, capped
  at 2,400 px (about 200 dpi on A4).
- **Enhance**: the paper's brightness is estimated per channel on a 200 px copy: a 5 px disk
  maximum filter wipes out the text, then a blur, then the copy is scaled back up. Each channel
  is divided by it, which removes shadows and colour casts. A levels curve follows: the darkest
  1 % (at most 110) becomes black and 222 or brighter becomes white. Auto mode keeps colour when
  at least 0.3 % of pixels are clearly saturated, and uses greyscale otherwise. Black & white uses
  Otsu, kept between 110 and 200.
- **PDF**: written by hand (catalog, pages, one DCTDecode image per page, so the JPEG goes in as
  is), 842 pt on the long side. No new dependency for it.
- **Sessions**: tables `scans` and `scan_pages` (migration 0038). Photos are stored upright
  (EXIF applied, HEIC converted) as JPEG, at most 3,200 px, in `HOMY_DATA_DIR/scans/<scan>/`, so
  corners always refer to the stored photo. Corners are fractions of the photo, clockwise from the
  top left, and must make a convex shape. The page version is bumped on every change, and clients
  cache previews by it. Previews are rendered on request at 1,000 px. Expired sessions are purged
  by the hourly storage schedule, like resumable uploads.
- **Inbox**: after reading, an image is paperwork when the AI calls it anything but a photo, or,
  without AI, when OCR found enough text. Documents must be on. When an outline is found, the
  PDF replaces the item's file (`{name}.pdf`) and the photo is released. A photo goes to Photos
  unchanged.
- **Scanner UI**: a full-screen dialog. On a touch device the camera opens (`getUserMedia`, back
  camera, up to 4K); elsewhere, or when the camera fails, the member chooses photos. The dock's
  camera button stays a quick capture into the Inbox, which now scans paperwork too.

## Risks
- Busy backgrounds (a patterned tablecloth) can defeat detection; the member then drags the
  corners, or the whole photo is used.
- The assumed focal length is off for zoomed or cropped photos; the proportions are then a few
  percent off.
