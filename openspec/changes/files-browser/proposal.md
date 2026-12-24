## Why

Files lists the household's files as folders, but it is a plain list: one folder at a time, a
preview per file, a ZIP per folder. Members want a real file manager to find their way around
Photos, Documents and the Inbox: views to choose from, two folders side by side, a selection to
act on, details at a glance and quick previews. This is the first of several changes toward a
full file manager (next: a free Files area with copy/cut/paste, trash and undo; then search,
favorites, share links and a WebDAV mount).

## What Changes

- The Files page becomes a file manager: a folder tree on the left, one or two panes (side by
  side or one above the other), and an info panel on the right (a sheet on phones).
- Each pane has its own back/forward history, a breadcrumb that can be typed into, and List
  (sortable columns), Icons (thumbnails, three sizes) and Columns (Miller columns with a preview)
  views. The path, view and split live in the URL.
- Selection: click, Cmd/Ctrl-click, Shift-click, a rectangle in Icons, Select all; a Select mode
  for touch screens. A selection downloads as one ZIP.
- Keyboard: arrows, Enter, Backspace, Space (Quick Look), Cmd/Ctrl-A, Cmd/Ctrl-I, Esc, and `?` for the
  list of shortcuts.
- Quick Look previews images, PDFs, videos, audio and text, with previous/next through the folder.
- Context menus on items, the pane background and breadcrumb segments, with the same actions in
  each pane's "…" menu.
- API: folders say what they are (`kind`) and whether the member may change them (`can_edit`);
  files carry their dates, `has_thumb` and `can_edit`; `GET /files/{id}/thumbnail`;
  `POST /files/zip` for a selection.
- Fix: a shared space's folder (`spaces/<name>`) could not be opened.

## Capabilities

### New Capabilities
- none

### Modified Capabilities
- `files`: views, panes, selection, info panel, Quick Look, thumbnails, selection downloads.

## Impact

- API: `GET /files/tree` (new fields), `GET /files/{id}/thumbnail`, `POST /files/zip`.
- Server: `homy-core/src/files_view.rs`, `homy-api/src/routes/files.rs`.
- Client: `packages/core/src/hooks/files.ts`, `apps/homy/src/routes/files/`,
  `components/file-preview.tsx` (video, audio, text); shadcn `toggle-group` and `kbd`.
