## Why
Albums are flat, so a member can't keep `Trips › 2026 › Lisbon` together, and on connected storages
every photo sits in a date folder, wherever it was filed. Phone sync (a later change) needs to
send a device folder to an album and sort it by date (`%year/%month`) inside it.

## What Changes
- Albums can hold sub-albums, at any depth up to 16. They can be created inside another album,
  moved, and renamed. Deleting an album moves its sub-albums and filed photos up to its parent.
- A photo has a home album: the album it is filed in. It can still be in other albums too.
- `POST /photos/file` files photos in an album, optionally with a pattern (`%year`, `%month`,
  `%month_name`, `%day`) that sorts them into sub-albums by date. Sub-albums are created as needed.
  For a photo still being processed, filing waits until its EXIF date is read.
- On connected storages and in the Files view, a filed photo goes to
  `<space>/Photos/<album>/<sub-album…>/<file>`. Renaming, moving or deleting an album moves the
  files. A photo only uses album names from the Family space or from its owner's own space;
  otherwise it keeps its date folder.
- Photos UI:
  - a breadcrumb for nested albums, and sub-album tiles;
  - an "Edit album" dialog with a parent picker, and "New sub-album";
  - "Move to album" for selected photos, with sort-by-date options and a live example path.
- `GET /photos?album_id=…&nested=true` includes the photos of sub-albums.

## Impact
- Migration `0029_nested_albums.sql`:
  - `albums.parent_id`;
  - `photos.home_album_id`;
  - `photos.home_pattern`.
- Server:
  - `homy-core/src/apps/photos/albums.rs` (new);
  - `storage/layout.rs`, `storage/place.rs`, `files_view.rs`;
  - the photo routes.
- Client:
  - `packages/core/src/apps/photos.ts`;
  - `apps/homy/src/apps/photos/{page,albums}.tsx`;
  - EN/FR strings.
- No breaking API change: `Album` gains `parent_id` and `album_count`; `Photo` gains
  `home_album_id`.
