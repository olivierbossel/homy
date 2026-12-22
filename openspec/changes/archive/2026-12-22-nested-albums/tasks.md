## 1. Server
- [x] 1.1 Migration: `albums.parent_id`, `photos.home_album_id`, `photos.home_pattern`
- [x] 1.2 `photos/albums.rs`: nesting, cycle and depth checks, delete moves contents up
- [x] 1.3 Filing with patterns; deferred until the EXIF date is read (`apply_pattern`)
- [x] 1.4 `layout::album_dirs` for storage paths and the Files view; relayout on album changes
- [x] 1.5 `POST /photos/file`, `nested` on `GET /photos`

## 2. Client
- [x] 2.1 Hooks and helpers (`useFilePhotos`, `topAlbums`, `albumTrail`, `albumOptions`, `patternNames`)
- [x] 2.2 Breadcrumb, sub-album tiles, edit dialog with parent picker, new sub-album
- [x] 2.3 "Move to album" with sort by date and a live example
- [x] 2.4 EN/FR strings

## 3. Tests
- [x] 3.1 Unit: patterns, album paths, client helpers
- [x] 3.2 Integration: nesting, cycles, filing by date, storage paths, rename, delete, private albums
- [x] 3.3 E2E: create Trips › Lisbon, file a photo by date, see it on the storage
