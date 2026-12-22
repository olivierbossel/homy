## 1. Server

- [x] 1.1 `files_view::entries`: photos, documents and open inbox items with readable paths, filtered by `Viewer` and enabled apps
- [x] 1.2 `files_view::tree`: folders with counts, sizes, encryption and storages; files; sort order
- [x] 1.3 `GET /files/tree`, `GET /files/{id}/content`, `GET /files/zip` (streamed, decrypting, `Missing files.txt`); no guests
- [x] 1.4 Unit tests (paths, tree) and integration tests (visibility, ZIP entries, decryption, apps off)

## 2. Client

- [x] 2.1 `useFilesTree`, `useFilesDownload` in `packages/core`; regenerate the API client
- [x] 2.2 Files page: breadcrumb, folder and file rows, lock and storage badges, preview dialog, ZIP download
- [x] 2.3 Nav entry (not for guests) and `/files?path=` route; EN/FR strings

## 3. End to end

- [x] 3.1 Browse to a month, open a photo, download the folder ZIP and check its entries
- [x] 3.2 A member sees Family and their own space; the owner doesn't see the member's
- [x] 3.3 Guests have no Files view
