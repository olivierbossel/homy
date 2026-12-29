## Why
A file, a folder or an album can have several links, for different people. They all look the same in the
list, so a member can't tell which one to change or stop.

## What Changes
- A member can give a link a name, when making it or later. The name shows in the share window and in
  Settings → Links.
- Visitors never see it.

## Impact
- Specs: `files`.
- Database: a `label` column on `file_shares`.
- API: `label` in `POST /api/files/shares`, `PATCH /api/files/shares/{id}` and the links they answer.
- Links to contacts already list the names of their books, and don't change.
