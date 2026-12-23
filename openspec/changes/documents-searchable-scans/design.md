## Decisions
- **When reading, not when scanning.** Scans are made in three places: the Scan button, the
  Inbox's chat photos and Telegram albums. All three end up read by `documents::index`, through
  the reader that already OCRs PDF pages. Adding the layer there covers every source in one
  place. The scan stays quick to save, and the layer arrives with the reading.
- **Rebuild, don't edit.** Homy's scan PDFs have a fixed shape (one DCT image per page), so
  `scan::pdf::parse` takes the JPEGs back out unchanged and `build` writes them again with text.
  No PDF library is needed, and the images aren't encoded again.
- **Placement.** OCR boxes are in the pixels of the `pdftoppm` rendering. They are scaled to the
  page image's pixels, then to points. Each line is set in Helvetica, sized to 80% of the box
  height, and stretched (`Tz`) to the box width, in rendering mode 3 (invisible), so selections
  follow the printed lines.
- **The swap.** A new file is stored and the document points to it, only if it still points at
  the old one. The old file is released and the document is placed again on the household's
  storage. Duplicate checks keep working from each file's own hash.
