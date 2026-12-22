## Why

Households putting their files on a NAS or a cloud bucket, or sharing a server, want files that
are unreadable on the disk while Homy keeps showing, searching and reading them.

## What Changes

- A storage can be set to encrypt every file Homy puts on it, in the age format (`….age`).
- A household can encrypt its members' private files wherever they are stored, the Homy server
  included; new private files are encrypted before they are written.
- Turning either on or off re-encrypts or decrypts existing files through the placement job.
- Owners can export a key (after their password) to decrypt files with the `age` CLI.

## Capabilities

### New Capabilities
- none

### Modified Capabilities
- `storage`: encryption of storages and private spaces, key export.

## Impact

- Migration `0026_storage_encryption.sql`; `age` crate; storage settings UI.
