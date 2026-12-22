## Context
Albums (`albums`, `album_photos`) were flat. Document folders already nest, with a
`parent_id`, a recursive-CTE cycle check, and deletion that moves the contents up. Storage paths
come from `storage::layout::placement`, and the Files view rebuilds the same paths from the
database.

## Decisions
- **Same rules as document folders.**
  - Each album keeps its own space, so a member can have a private sub-album in a Family album.
  - Moving an album inside itself is refused.
  - Deleting an album moves its sub-albums up a level.
  - Nesting stops at 16 levels.
- **One home per photo.** `photos.home_album_id` is the album a photo is filed in. Adding a photo
  to an album (`POST /albums/{id}/photos`) does not change its home, so a photo can sit in many
  albums with one folder on storage. Filing a photo removes it from its previous home album.
  Removing it from its home album sends it back to the date folders.
- **Album names never leak.** A photo's folder uses its album path only when every album on the
  path is in the Family space or the photo owner's own space. Otherwise, a Family photo in Ana's
  private album would show her album's name under `shared/`. The rule (`layout::album_dirs`) is
  shared by the storage layout and the Files view.
- **Patterns wait for the date.** `home_pattern` stores the pattern next to the home album until
  the thumbnail job has read the EXIF date. `apply_pattern` then finds or creates the sub-albums
  (under an advisory lock, matching names without regard to case, in the parent's space). It
  moves the home to the leaf album and relayouts the file. A photo that can't be read is filed by
  the date it was added. Until then, placing the file on a storage waits, so it moves only once.
- **Month names** follow the uploader's language (EN/FR).
- **Folder order in Photos:** year and month folders come first, newest first, then albums by name.

## Risks
- A household with many photos in one album tree relayouts them all when the top album is
  renamed. That is the same cost as renaming a document folder: one place job per file.
- `albums.sort` (date or name), mentioned in the plan, is left out. Sub-albums sort by name.
