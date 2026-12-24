## 1. Data
- [x] 1.1 Migration 0121: `files_favorites`, `files_recent`

## 2. Server
- [x] 2.1 `files_find`: search (names, Documents text, within, type), favorites, recents
- [x] 2.2 Routes and OpenAPI; uploads record recents
- [x] 2.3 Integration tests (search by name and text, private items, favorites follow moves, recents)

## 3. Client
- [x] 3.1 Hooks (`useFilesSearch`, `useFilesFavorites`, `useFilesRecents`, `useFilesTouch`), EN/FR strings
- [x] 3.2 Search box (`/`), results view with filters, Recents view, Favorites in the folder tree
- [x] 3.3 "Add to Favorites" / "Show in folder" in menus; opens and downloads record recents

## 4. Checks
- [x] 4.1 e2e: search by name and text with filters, show in folder, private items; favorites and recents
