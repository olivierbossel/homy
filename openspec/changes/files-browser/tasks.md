## 1. Server

- [x] 1.1 Entries carry their space, dates, `can_edit` and `has_thumb`; shared spaces split into `spaces/<name>`
- [x] 1.2 Folders carry `kind`, `can_edit` and `modified_at`; sort by kind instead of depth
- [x] 1.3 `GET /files/{id}/thumbnail` (photo thumbnails, scaled images) and `POST /files/zip` for a selection
- [x] 1.4 Unit tests (folder kinds) and integration tests (kinds and rights in a read-only space, thumbnails, selection ZIP)

## 2. Client

- [x] 2.1 Core: `useFilesThumb`, `useFilesPreview`, `zipSelection`, sorting, selection, path and type helpers with unit tests
- [x] 2.2 Page: folder tree, panes with history, breadcrumb and typed path, List/Icons/Columns views, sort, icon sizes
- [x] 2.3 Selection (mouse, keyboard, rectangle, Select mode), context menus, "…" menus, selection downloads
- [x] 2.4 Info panel (sheet on phones), Quick Look with previous/next, split view, shortcuts dialog
- [x] 2.5 `FilePreview` shows video, audio and text; EN/FR strings

## 3. End to end

- [x] 3.1 Browse, select, info, Quick Look with arrows, selection ZIP, views, Backspace, folder ZIP, split view
- [x] 3.2 A member sees Family and their own space; a space a member only reads is marked Read only
- [x] 3.3 Guests have no Files view
