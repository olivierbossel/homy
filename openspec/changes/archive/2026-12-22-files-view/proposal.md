## Why

With files on a NAS or a bucket under readable folders, members want the same view inside Homy:
browse the household's files as folders, see where each one is stored and whether it is
encrypted, and take a whole folder away as one download.

## What Changes

- A core **Files** page (`/files`) shows the household's files as folders: `Photos/<space>/<year>/<month>`,
  `Documents/<space>/<folders>` and `Inbox/<space>`, the same layout connected storages use.
- The tree is built from the database, so it is the same wherever files are stored, and it only
  shows what the member may see (Family, their own space, supervised children) in apps that are on.
- Each folder shows its file count and size, a lock when every file in it is encrypted, and the
  storage it is on; each file opens in a preview with a download button.
- "Download folder" (or "Download everything" at the top) streams a ZIP, decrypting encrypted files.
  Files whose storage is unreachable are left out and listed in `Missing files.txt`.
- Guests have no Files view.

## Capabilities

### New Capabilities
- `files`: the Files view and folder downloads.

### Modified Capabilities
- none

## Impact

- API: `GET /files/tree`, `GET /files/{id}/content`, `GET /files/zip`.
- Server: `homy-core/src/files_view.rs`, `homy-api/src/routes/files.rs`; `async_zip` and `tokio-util`.
- Client: `packages/core/src/hooks/files.ts`, `apps/homy/src/routes/files.tsx`, a nav entry, EN/FR strings.
