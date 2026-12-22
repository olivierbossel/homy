## Decisions

- **age, X25519.** Each storage that encrypts and each household's private spaces get their own
  identity, sealed with the server key (`storage_identities`). `files.identity_id` records the
  key a stored file is encrypted with; reads decrypt with it.
- **One mover.** `storage.place` computes the wanted key next to the wanted place: the storage's
  key if it encrypts, else the private key for a private file when the household encrypts private
  spaces, else none. A file whose key differs is rewritten (decrypt, encrypt, copy, verify the
  written size, switch, delete the old copy), so toggling encryption, sharing a private file with
  the family, or moving storages all reuse the same resumable path.
- **Names.** Encrypted files keep their readable path plus `.age` (the ` (n)` suffix goes before
  it). On the server the content key becomes `<sha>.<key id>.age`, so deduplication still works
  among files with the same key.
- **No cleartext for private files.** With private encryption on, `files::put` encrypts before
  the first write.
- **Export** asks for the owner's password and returns the `AGE-SECRET-KEY-1…` text.
- Whole files are encrypted in memory, like reads and writes elsewhere; uploads are capped by
  `HOMY_MAX_UPLOAD_MB`.

## Risks

- Losing the server key loses every key: the docs say to back it up, and keys can be exported.
