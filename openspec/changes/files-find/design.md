## Context

`files_view::index` already builds every folder and file a member may see, with its path. Search,
favorites and recents are views over that index, so access rules stay in one place.

## Decisions

- **Name search over the index, not SQL.** The index is built per request from the member's
  visible items; filtering it by folded words is fast at household scale and never shows an item
  the member can't see. Trigram indexes can come later if households get large.
- **Text search reuses Documents.** `documents::list` with `q` already ranks full text (and
  embeddings when AI is on); its hits are mapped back to Files paths and flagged `by_content`.
  A failure there (no AI provider, say) leaves name results intact.
- **Favorites point to items, not paths.** A favorite stores the item kind and id (album,
  Documents folder, Files folder, photo, document, inbox item, Files file) and its path at the
  time; it is resolved through the index on every read, so moves and renames follow and items
  that are no longer visible or are in the Trash disappear. App and space folders, which have no
  id, are stored by path.
- **Recents are capped per member** (50) and updated on open (Quick Look), download and upload.
  Recording a file checks it is visible (404 otherwise).

## Risks

- Building the index per search is O(items); acceptable for households, revisit with a cache if
  it shows in traces.
