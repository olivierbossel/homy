## Decisions
- **Paths stay `<space>/Files/…`.** They are shared with storages, WebDAV and share links. The page
  treats a space and its Files area as one step, so neither `shared` nor `Files` shows.
- **The API still opens any folder by its path.** Only the top, search, Favorites, Recents and the full
  ZIP are limited to the Files area: access rights don't change, and WebDAV uses the same index.
- **The Trash is unchanged.** Photos and documents deleted from a mounted drive go there, and it is the
  only place to restore them from.
- **The page no longer makes links to albums and documents, nor moves files between apps.** Both were
  only reachable through the folders that are gone. The API and the drive still do them.
