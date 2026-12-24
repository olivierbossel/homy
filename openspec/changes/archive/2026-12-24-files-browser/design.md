## Context

The Files view is built from the database (`files_view::entries`): every file belongs to a photo,
a document or an inbox item, and folders are spaces, apps, albums, dates and Documents folders.
It stays read-only in this change: write operations need a free Files area and a mapping of each
operation to what the apps do, which is the next change.

## Decisions

- **Folder kinds from the entries.** Each entry knows how many path segments name its space
  (1 for `shared` or a member, 2 for `spaces/<name>`), so a folder's kind follows from its depth
  and the app: spaces group, space, app, then album/date (Photos) or folder (Documents). A
  shared space's name used to be one path segment containing `/`, which made its folder
  unreachable; it is now split into two.
- **`can_edit` from the space.** A folder or file may be changed when the member can edit its
  space (`Viewer::can_edit`); `spaces` itself never. The UI uses it to label items Read only now,
  and to hide write actions in the next change; the server checks again on every write.
- **Thumbnails.** Photos reuse their thumbnail (a video its poster); other JPEG/PNG/WebP images
  up to 30 MB are scaled down on the fly with the photo pipeline and cached by the browser for a
  day. Nothing is stored. 404 means "show the icon".
- **Previews.** Photos preview through the Photos app's browser-friendly copy (a JPEG for HEIC,
  the playable copy of a video), other files through `/files/{id}/content`. Text over 1 MB and
  files over 200 MB are not previewed.
- **Client state.** Each pane is a `usePane` hook: path (in the URL), its own history, view (URL,
  then the device's last choice), sort and selection. Selection order and ranges are pure
  functions in `packages/core` (tested there). The page owns the two panes, so the info panel,
  Quick Look and header act on the focused one.
- **No info endpoint.** The tree already carries what the info panel shows; a document's tags
  and date come from the Documents app when it is on.

## Risks / Trade-offs

- Every tree, thumbnail and download call rebuilds the member's entries. That is fine for a
  household's files; an index can come with search.
- Thumbnails for non-photo images are decoded on each cache miss; they are small and cached by
  the browser.
