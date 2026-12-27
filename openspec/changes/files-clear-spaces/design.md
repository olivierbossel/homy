## Decisions
- **Names in the app, folders on the server.** Paths stay the identity of an item (URLs, API, WebDAV,
  storages). `SpaceInfo.folder` lets the app turn the start of a path into the space's name, which
  depends on the language and on who looks ("Mine").
- **Only the top is special.** `Index::home` builds the top for the app; `Index::tree` stays as laid out
  on a storage, for WebDAV and share links. A mounted drive doesn't follow the selection: a sync
  program would take folders that come and go for deletions.
- **The selection hides, it doesn't forbid.** A path into a space that isn't selected opens, as items do
  by id in the other apps.
- **Emptying the Trash reads the same list as the page**, so nothing goes for good unseen.
- **Spaces are not search results**: they would match on folder names members never read.
