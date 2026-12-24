## Context

Files resolves everything through `files_view::index` for a viewer. A link has no viewer of its
own: it is opened by anyone holding it.

## Decisions

- **Resolve through the creator.** Opening a link builds the creator's index (their current
  access, apps and the Trash) and finds the item by kind and id there. Moves and renames follow;
  the Trash, a lost access or a member who left (no context: refused, never the system viewer)
  stop the link. Inside a shared folder, visitor paths are appended to the item's path and looked
  up in that index, so `..` (refused by `split_path`) or a sibling can't be reached.
- **Only items with an identity** (files, albums, Documents and Files folders) can be shared, so a
  link keeps pointing at the same thing.
- **Token**: `hs_` + 32 random bytes; the hash finds the link, and a copy sealed with the server
  key lets its creator copy the link again (a database dump alone doesn't reveal links).
- **Password**: argon2 hash. `unlock` answers a grant = SHA-256(token hash, password hash): only
  the server can compute it, it dies when the link changes, and it can ride in URLs for `<img>`
  and downloads. The visitor's page keeps it for the tab (sessionStorage).
- **Downloads off** still shows files inline (images, PDF, text) but refuses attachments and ZIPs.
- **Children**: a link made by a member whose uploads need approval starts `pending`; a manager
  who supervises them approves or refuses it in Settings → Shared links. No new approvals kind.
- **Public page in the web app** at `/s/$token`, outside the signed-in shell; it calls the API with
  plain `fetch` and no token, so a visitor signed in elsewhere isn't signed out by a 401.
- **Link address**: the remote-access public address when set; else the address the app is
  served from, and the dialog says links only open where the server is reachable.

## Risks

- Password guessing: argon2 makes each try slow; no rate limit yet.
