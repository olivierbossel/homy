## Why

Members want to send a file or a folder to someone outside the household (a wedding's photos, a
plan for a contractor) without making them an account, and to stop it again.

## What Changes

- Share links to a file, an album, a Documents folder or a Files folder: optional expiry, optional
  password, downloads allowed or not. The creator copies the link again at any time and stops it.
- A public page `/s/{token}` in the web app: no account needed. It shows a file with its preview,
  or a folder to browse with thumbnails, and downloads (files, and folders as ZIP) when allowed. A
  link with a password asks for it first.
- A link shows its item through its creator's eyes: it stops working when the item is in the
  Trash (and works again when restored), when the creator can't see it any more or leaves, when
  it expires or is stopped. Nothing outside the shared folder can be reached.
- A child's link waits until a guardian approves it.
- Settings → Shared links lists the member's links (a manager can show everyone's), with views,
  copy, show in Files, stop, approve and refuse. Files menus get "Share link…".
- API: `GET|POST /files/shares`, `DELETE /files/shares/{id}`, `POST /files/shares/{id}/decision`;
  public `GET /s/{token}`, `POST /s/{token}/unlock`, `GET /s/{token}/tree|content|thumbnail|zip`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `files`: share links.

## Impact

- Migration 0122 (`file_shares`). Links are not part of backups (like tokens).
- `homy-core`: `files_share`; `homy-api`: `routes/share.rs` (public), management in `routes/files.rs`.
- The app: share dialog, Settings → Shared links, the public `/s/$token` page; hooks and strings.
