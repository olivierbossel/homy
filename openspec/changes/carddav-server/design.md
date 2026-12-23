## Storage
- `contacts.dav_name` (the resource name, `<id>.vcf` for contacts made in Homy, the client's name
  otherwise; unique per book) and `contacts.vcard` (the last card a client sent, photo removed).
- `contact_group_cards`: Apple group vCards (`X-ADDRESSBOOKSERVER-KIND:group`) of a book: name,
  UID, resource name and raw card. Their members are not stored: a group's members are the
  book's contacts that have the group's name among their groups.
- `address_book_changes(seq, address_book_id, dav_name)`, filled by triggers on `contacts` and
  `contact_group_cards` like `log_event_change`. A contact whose groups change also logs the
  group cards of the old and new groups, so their member lists sync. Photos bump the contact's
  `updated_at`, which logs it. Rows of a deleted book are removed with it.
- ETag = `"<seq>"`, CTag and sync token = the book's latest seq, as for calendars.

## Reading and writing cards
- GET renders the card from Homy's fields (vCard 3.0, photo inline), then appends the raw card's
  properties Homy doesn't read (and their `itemN.` groups), so a client's extra data survives
  edits in Homy.
- PUT parses one card. A group card replaces the group: members listed by `urn:uuid:` get the
  group, others lose it; a renamed group is renamed on its members. A contact card replaces the
  fields Homy models; Homy-only fields (favorite, member link) stay. No PHOTO removes the photo,
  unless the card has a PHOTO Homy can't read (a URL). A card without a name gets its
  organization, first email or phone, else "No name".
- Writes need a book the member may write (Family or theirs) that isn't read-only; 403 otherwise.
  Another member's book is 404. `If-Match`/`If-None-Match` give 412 as for CalDAV.

## Routes
`routes/dav.rs` gets `Path::BookHome`, `Path::Book(id)` and `Path::Card(id, name)`, and
collections become an enum over calendars and books, so PROPFIND, REPORT (sync-collection) and
the precondition code are shared. Gating: `/dav/calendars/*` needs Calendar, `/dav/addressbooks/*`
needs Contacts, `/dav/` and `/dav/principal/` need either; each home set is only advertised when
its app is on. `MKCOL` with an `addressbook` resource type creates a book in the member's own
space; PROPPATCH renames it.

## Device setup
- `profiles::redeem` accepts a member with Calendar or Contacts on; the profile has a CalDAV
  payload when Calendar is on and a CardDAV payload when Contacts is on, under one app password.
  The link is made from `/api/calendar/devices/profile` or `/api/contacts/devices/profile` (the one
  of the app that is on) and served from both prefixes.
- App passwords stay one kind (`scope = 'dav'`); `/api/contacts/app-passwords` lists, creates and
  revokes the same ones as `/api/calendar/app-passwords`.
- Android: one "Homy" account, two sync adapters (calendar and contacts authorities). `connect`
  takes `calendars` and `contacts` flags and asks for the matching permissions; `status` says
  which are on. Contacts sync keeps one raw contact per card (`SOURCE_ID` = resource name,
  `SYNC1` = ETag, `SYNC2` = book href, `SYNC4` = the server's card without photo, so uploads keep
  what Android doesn't map) and one group per address book. New phone contacts go to the book of
  their group, else the first writable book.
- Client: the adapter interface gains the flags; `useConnectContactsDevice` keeps calendars on
  when they already are, and the Calendar side keeps contacts. On Apple, one dismissal hides both
  offers, since one profile carries both accounts.
