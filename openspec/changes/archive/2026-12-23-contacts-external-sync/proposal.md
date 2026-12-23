## Why
Connected accounts give Homy a member's mail and calendars, but not their contacts: a member who
keeps their address book at Google, Microsoft, iCloud, Fastmail or on a Nextcloud has to export
and import vCards by hand, and changes never flow back. The Contacts app already has address
books with room for an external source, and a CardDAV server for phones; it lacks the client side.

## What Changes
- The contacts service of a connection becomes available (it was hidden until now) while Contacts
  is on for the member.
- A member adds address books of a connection to Homy, each into a space (their own by default,
  or the Family's or a shared space they can edit). Each one syncs both ways:
  - CardDAV for Google (OAuth), iCloud, Fastmail, Nextcloud and any CardDAV server;
  - Microsoft Graph contacts for Microsoft accounts.
- Changes made in Homy (the app, the assistant, a phone over CardDAV, a merge or a move) are sent
  first, then the account's changes are read; the account wins a conflict. Sync runs every 15
  minutes, when a member checks the connection, and right after a book is added.
- Turning contacts off on a connection, or disconnecting, removes its address books from Homy and
  changes nothing on the account.
- **BREAKING** (internal): `address_books.account_id` now references `connections` instead of
  `calendar_accounts` (no code set it before).

## Capabilities
### New Capabilities
_None._

### Modified Capabilities
- `contacts`: external address books that sync with a connected account.
- `connections`: the contacts service, its address book picker and what turning it off removes.

## Impact
- Migration `0091_contacts_external.sql`: remote columns on `contacts`, `contact_remote_deletes`,
  a trigger marking Homy-side changes, `address_books.account_id` → `connections`.
- `homy-core/src/apps/contacts/remote/` (sync, CardDAV client, Graph mapping);
  `contacts/dav.rs` gets a transaction-level card write used by the sync.
- `homy-core/src/connections/`: contacts service ready, Google CardDAV scope, unlink removes books.
- API: `GET/POST /connections/{id}/address-books`; `POST /connections/{id}/check` also syncs books.
- App: an address book picker in Settings → Connected accounts.
- Built on `shared-spaces` (books carry `space_id`).
