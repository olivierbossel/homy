# One Share window, and links to documents

## Why
Sharing was a different entry, window and vocabulary in each app: "Share…" moved an item to a space,
"Share link…" made a link to a file or an album, "Share by link…" a link to address books or
calendars, and a contact had a QR code of its own. Documents could not be shared by link at all, and
no link let visitors change a file.

## What Changes
- One entry, **Share…**, in the menu of everything that can be shared. It opens one window with a tab
  for each way the item can be shared: in Homy, by link, by email, as a contact card. With one way
  only, there are no tabs.
- Links to a document and to a folder of Documents, with the same options as every link: a name, an
  end, a password, downloads.
- A link to files or documents may let visitors make changes: off unless the member turns it on.
- A link's name is what visitors see, for every kind of link. Names given while they were private
  stay private.
- Wrong passwords are limited for links to address books and calendars too.
- A link can be sent by email from Homy when the server can send emails and has a public address.
- Every link can be shown as a QR code.

## Impact
- Specs: spaces, files, documents.
- Server: `share_links.rs` (rules of every link), `files_share.rs`, `share_mail.rs`, `/api/s/*`,
  `/api/shares/*`, migration 0188.
- App: `components/share/`, visitor pages, Settings → Links.
