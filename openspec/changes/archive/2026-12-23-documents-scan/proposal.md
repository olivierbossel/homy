## Why
Paper still arrives every week: letters, receipts, forms. A phone photo of a page is crooked,
shadowed and shows the table around it. It reads badly, prints badly and looks nothing like the
scans the rest of the archive holds. Members want to scan a document with a "Scan" button, or
just send a photo to the assistant on WhatsApp or Telegram, and get a clean, straight page.

## What Changes
- **Scan pipeline** (server, `homy-core/src/scan/`):
  1. Find the page's outline in the photo (edges and bright areas, then the biggest
     four-cornered shape).
  2. Straighten the page along its corners. Its true proportions are recovered from the
     perspective.
  3. Even out the lighting, so shadows and colour casts go and the paper turns white.
  4. Apply a colour mode: auto, colour, greyscale, black & white or the original photo.
  5. Bind the pages into a PDF.
- **Scan sessions** in Documents. A member adds photos one page at a time and sees the corners
  that were found. They can then move the corners, turn a page, change its mode, reorder or remove
  pages, and save. Saving makes one PDF document, which is read (OCR included) and indexed like any
  upload. A session belongs to its member only and expires a day after its last change.
- **Scanner** in the app: a **Scan** button in Documents opens a full-screen scanner. It shows the
  camera on phones and offers to choose photos elsewhere. A page strip shows the finished pages,
  and a corner editor lets the member fix each one.
- **Chat and Inbox photos**: when Documents is on, a photo of paperwork sent to the Inbox (the
  dock's camera, WhatsApp, Telegram) is turned into a scanned PDF when its page outline is found.
  It is then filed as before. Ordinary photos and screenshots stay as they are.
- Camera permission on Android; the iOS camera prompt mentions scanning.

## Non-goals
A text layer inside the PDFs (the text is read and indexed server-side). On-device capture with
VisionKit or ML Kit. Live edge detection in the camera view. Combining several chat photos into
one document. Scan settings (part of `documents-organize`).
