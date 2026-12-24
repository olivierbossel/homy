## Why

Members want their household files on their computer like any other drive: open a spreadsheet in
its desktop app, drag a folder in from Finder or Explorer, save back.

## What Changes

- WebDAV (class 1 and 2) at `/dav/files/` over the same Files paths as the app: PROPFIND, GET,
  HEAD, PUT, MKCOL, DELETE, COPY, MOVE, PROPPATCH, and advisory LOCK/UNLOCK, so macOS Finder,
  Windows Explorer and Linux file managers mount it read/write.
- Every change goes through the Files operations: a file put in an album becomes a photo, in
  Documents a document; a delete goes to the Trash; refusals (renaming a photo, writing to a
  read-only space) answer 403. Saving over a Files-area file updates it in place (no Trash copy).
  Desktop clutter (`._*`, `.DS_Store`, `Thumbs.db`, `desktop.ini`) is accepted and never stored.
- Sign-in with the member's email and an app password (the same as calendar and contacts sync).
  Guests are refused.
- Files gets a "Connect a computer" dialog: the address, the user name, how to mount on Mac,
  Windows and Linux, and the member's app passwords (create, revoke).
- API: `GET|POST /files/app-passwords`, `DELETE /files/app-passwords/{id}`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `files`: WebDAV access.

## Impact

- `homy-api`: `routes/dav_files.rs`, routed before the CalDAV/CardDAV handler; `files_ops::overwrite`.
- The Files page (mount dialog), hooks and strings. No migration.
