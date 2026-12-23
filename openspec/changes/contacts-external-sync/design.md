## Context
Address books (0080) already carry `source` (`local`, `carddav`, `google`, `microsoft`),
`account_id`, `remote_id`, `read_only`, `synced_at` and `sync_error`, and live in a space
(`space_id`, shared-spaces). Calendars sync external calendars with the same shape: a dirty flag
set by a trigger unless `homy.syncing` is on, a table of remote deletions, push then pull with
ETags, and a one-minute loop that syncs what is due.

## Goals / Non-Goals
- Goals: two-way contact sync for every provider of the catalog that offers contacts; one code
  path for storage (vCard through `contacts::dav`); the same conflict rule as calendars.
- Non-Goals: pushing Apple group cards made or changed in Homy (groups come from the account and
  are read only); sync tokens (`sync-collection`, Graph delta): an ETag listing every 15 minutes
  is enough for household address books; Google "Other contacts".

## Decisions
- **Google over CardDAV, not the People API.** Google's CardDAV takes OAuth bearer tokens, lists
  ETags and serves vCard 3.0, so Google, iCloud, Fastmail, Nextcloud and other servers share one
  client. Scope `https://www.googleapis.com/auth/carddav` (replaces `auth/contacts` in the
  catalog). Google creates cards with `POST` to the collection (the server names them, `Location`
  gives the href); other servers get `PUT` with `If-None-Match: *` at a name Homy picks. Discovery
  starts at `https://www.googleapis.com/.well-known/carddav` (endpoint `google_carddav`,
  overridable for tests).
- **Microsoft over Graph.** `/me/contactFolders` (plus the default `/me/contacts` folder) are the
  books; a contact maps to a vCard `Card` and back (names, emails, phones, addresses, company,
  title, department, birthday, notes, categories, nickname, websites, IM addresses). The Graph
  `changeKey` is the ETag. Other vCard fields stay in Homy only.
- **`account_id` points at `connections`.** It already means "the external account a book comes
  from"; nothing set it before, so the foreign key changes in place and `books.rs` stays as it is.
  Disconnecting removes the books (`ON DELETE CASCADE`), and with them their contacts.
- **Storage through `contacts::dav`.** A remote card is stored with the same parser and write path
  as a card a phone sends (`dav::put_synced`, in the sync's transaction with `homy.syncing` on),
  keeping unknown properties and photos. A read-only book only refuses members, not the sync.
- **Dirty tracking like events.** `contacts.remote_href`, `remote_etag`, `remote_dirty`;
  `contact_remote_deletes(address_book_id, remote_href, remote_etag)`. A trigger marks a change
  in a synced book dirty, records a deletion or a move out of it, and a new or removed photo marks
  its contact dirty. Writes of the sync itself set `homy.syncing`.
- **Conflicts:** a `412` on push drops Homy's version (its ETag is cleared so the next read
  replaces it), as for calendars.
- **Placement.** A book is added into a space the member can edit (`Viewer::resolve`), their
  personal space by default. Who sees it follows the space; only the connection's member can add
  or remove books of the connection.

## Risks / Trade-offs
- A full ETag listing per book per sync costs one PROPFIND (CardDAV) or a paged list (Graph); fine
  for hundreds of contacts every 15 minutes, to revisit with sync tokens if needed.
- Google CardDAV scope naming is not in Google's CardDAV page; checked by the manual test.
- Fields Graph can't hold (dates other than birthday, related people, photos) aren't sent to
  Microsoft and are kept in Homy; a contact changed at Microsoft keeps them as long as it maps.

## Migration Plan
`0091` adds columns and triggers; existing books are local and stay untouched.
