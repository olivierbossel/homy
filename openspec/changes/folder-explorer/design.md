## Decisions
- **One level per request.** `Storage::list` walks everything, which takes minutes on a NAS. The
  explorer uses `list_dir`, limited to 20 seconds.
- **Browsing a form that isn't saved.** The settings go through the same `authorize` as connecting,
  so browsing reaches nothing the owner couldn't connect. When editing, secrets left out are the
  stored ones, as when saving. A private key gets a temporary file, removed afterwards.
- **Server folders** are resolved (links followed) and must be under `HOMY_STORAGE_ROOTS`.
- **Secrets stay out of the client's cache keys**: each visit of the explorer has its own number.
- **Mail folder names** are kept readable (`Reçus`) and turned into IMAP's modified UTF-7 when the
  folder is opened. Names already saved in that form are sent as they are.
- **One explorer, several sources**: the component only knows `start`, `list` and `create`. The
  Files page's tree isn't reused, being tied to Homy's own files, drops, Favorites and Trash.
