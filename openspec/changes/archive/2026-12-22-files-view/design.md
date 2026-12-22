## Context

Connected storages lay files out under readable paths (`storage/layout.rs`). Files stored on the
Homy server keep content-addressed keys. Members still want one folder view of everything.

## Goals / Non-Goals

**Goals:** browse by folder in Homy, see storage and encryption, download folders as ZIPs.
**Non-goals:** editing (moving, renaming) from the Files view; listing what is on a storage but
not in Homy (that is `storage-import`).

## Decisions

- **Built from the database, not by listing storages.** Listing a NAS is slow and fails while it
  sleeps; the database already knows every file, its owner, date, folder and title. Paths follow
  the storage layout rules (`clean_name`, ` (n)` on clashes, member names for spaces) so the view
  matches what a member sees on the NAS.
- **Visibility is `spaces::Viewer`.** The SQL filter is `Viewer::sql`; the owner does not see a
  member's private space, like everywhere else. Apps that are off are left out.
- **The whole tree is computed per request** and then cut to the asked folder. A household has at
  most tens of thousands of files; this keeps the code simple and the counts exact.
- **ZIPs are streamed** with `async_zip` (stored, not deflated: photos and PDFs are already
  compressed) through a `tokio::io::duplex` pipe into the response body. Each file is read with
  `files::content`, which decrypts. A file that can't be read is skipped and named in
  `Missing files.txt` rather than failing the whole download.
- **Downloads go through the API client** (fetch with the bearer token, then save the blob), as
  photo downloads already do.

## Risks / Trade-offs

- Very large folders are held by the browser as one blob before saving. Acceptable for a
  household; a token-in-URL download can come later if needed.
