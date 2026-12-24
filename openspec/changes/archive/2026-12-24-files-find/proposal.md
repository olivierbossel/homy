## Why

With a Files area and every app's files in one tree, members need to find things without knowing
where they are, get back to the folders they use every day, and reopen what they just looked at.

## What Changes

- Search in Files: words matched in file and folder names (without case or accents), and documents
  matched by their text through the Documents search when that app is on. Results show where each
  item is; filters for where to search (everywhere or the current folder) and the kind of item.
  `/` goes to the search box, Escape closes the results.
- Favorites: each member pins folders and files from their menu; they show at the top of the folder
  tree and follow the item when it is moved or renamed. Items the member can no longer see, or that
  went to the Trash, drop out.
- Recents: the files a member opened, downloaded or uploaded lately (the last 50), newest first.
- Results and recents have the same menu as files (open, show in folder, download, favorite, copy,
  cut, rename, Trash).
- API: `GET /files/search`, `GET|POST /files/favorites`, `DELETE /files/favorites/{id}`,
  `GET|POST /files/recent`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `files`: search, favorites and recents.

## Impact

- Migration 0121 (`files_favorites`, `files_recent`).
- `homy-core`: `files_find`; `files_ops::upload` records recents.
- The Files page in `apps/homy`, hooks and strings in `packages/core`.
