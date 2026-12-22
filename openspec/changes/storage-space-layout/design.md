## Context

Change 1 laid out files app first. The household owner prefers one folder per person.

## Decisions

- **Space folder names:** `shared` for the Family space (as asked), the member's name otherwise.
  A member literally named "shared" gets `shared (member)`. Names stay readable, so the layout
  stays useful when browsing the NAS directly.
- **Thumbnails stay in `.homy/thumbs/`:** they belong to Homy, not to a person.
- **Moving existing files:** a migration inserts a `storage.place` job for every Homy file on a
  connected storage (imported files are never moved). The placement job already moves a file
  whose path differs from where it belongs, so no new code path is needed.
- **The Files view uses the same paths**, keeping in-app browsing, ZIPs and the NAS identical.

## Risks / Trade-offs

- The old app-first folders are left empty after the move; storages don't all remove empty
  folders on rename. They can be deleted by hand.
