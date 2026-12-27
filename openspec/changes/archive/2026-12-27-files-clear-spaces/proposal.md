## Why
The top of Files shows the folders of a storage: `shared`, `spaces`, members' full names. Nothing says
that `shared` is Family or that `spaces` holds the shared spaces, and a parent sees their child's folder
without knowing why. Every other app shows Mine, Family and the spaces the member selected.

## What Changes
- The top of Files lists the selected spaces, the shared ones too, under their own names, with who sees
  each. The `spaces` folder is gone from the app.
- Breadcrumbs, search results, Recents, Favorites, the Trash and details use the same names; a typed
  path takes either.
- Search, Recents, Favorites, the Trash and "Download everything" follow the selection. Emptying the
  Trash deletes only what it lists.

## Impact
- Specs: `files`, `spaces`.
- Code: `homy-core/src/{files_view,files_find,files_ops,spaces}.rs`, `routes/files.rs`,
  `packages/core/src/hooks/files.ts`, `apps/homy/src/routes/files/`.
- No migration. Folders on storages, on a mounted drive and in ZIP files keep their names, and links
  keep working.
