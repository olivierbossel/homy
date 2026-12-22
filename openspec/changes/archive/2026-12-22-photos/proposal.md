## Why
Families keep photos everywhere. Homy already stores documents per space; photos are the most
asked-for thing to keep next to them, shared with the family or kept to oneself.

## What Changes
- New app `photos` (ninth app, on by default, can be turned off per household or member).
- Upload JPEG, PNG or WebP into Mine or Family, within the space's storage quota.
- A background job makes a 512 px thumbnail, turns the image upright and reads the date taken
  from EXIF (in the uploader's time zone unless EXIF gives the offset).
- Timeline by month, filter by space, albums (Mine or Family) that count only visible photos.
- Inbox: the reader can call an image a `photo`; a confident one is filed to Photos by itself,
  and review offers "Save to Photos". Chat replies say it was saved to Photos.
- Assistant tool `find_photos` (read-only).
- App: Photos page (grid by month, lightbox, albums, selection), Today card with the latest
  Family photos.

## Non-goals
- HEIC, video, faces, maps, sharing outside the household, editing.
