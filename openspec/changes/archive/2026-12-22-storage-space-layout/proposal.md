## Why

On a NAS, the household wants each person's data in one place: `Homy/Ana Keller/…` holds
everything of Ana's, `Homy/shared/…` everything the family shares. Grouping by app first
(`Photos/<space>/…`) scatters a person's files across folders and makes it harder to back up,
share or hand over one person's data.

## What Changes

- Files on connected storages are laid out space first, then app:
  `<member>/Photos/<year>/<month>/…`, `<member>/Documents/<folders>/…`, `<member>/Inbox/…`, and
  `shared/<app>/…` for the Family space. Files with no app go to `shared/Other/`.
- A member whose name is "shared" gets `shared (member)` so the Family folder stays unique.
- The Files view mirrors this layout (spaces at the top, then apps), and ZIP entries follow it.
- A migration queues every file already on a connected storage to move to its new path.

## Capabilities

### New Capabilities
- none

### Modified Capabilities
- `storage`: the readable layout is space first.
- `files`: the Files view and ZIPs follow the same layout.

## Impact

- `storage/layout.rs`, `files_view.rs`; migration `0028_storage_space_layout.sql`.
- Tests and docs updated for the new paths.
