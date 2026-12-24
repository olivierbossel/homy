## Decisions

- **Same paths, same operations.** `/dav/files/<path>` is the Files path; the handler builds the
  member's index for reads and calls `files_ops` for writes, so access, approvals, conversions and
  the Trash behave exactly as in the app.
- **PUT** on a new name uploads into the parent folder (`conflict: ask`). On an existing Files-area
  file it replaces the bytes in place (`files_ops::overwrite`): editors save often, and a Trash copy
  per save would flood it. Over a photo or a document it is refused: those change in their app.
- **COPY/MOVE**: `Destination` must be under `/dav/files`; with `Overwrite: T` (default) what is
  there goes to the Trash first, with `F` the answer is 412. A move within a folder is a rename;
  otherwise a transfer, then a rename when the destination name differs.
- **Depth**: `infinity` is answered as 1; clients walk down themselves.
- **Locks** are advisory (a token, no enforcement): Finder and Office lock before writing, and
  household files rarely see concurrent writers. Real locks can come later.
- **Large files**: the body is read up to `HOMY_MAX_UPLOAD_MB`.
