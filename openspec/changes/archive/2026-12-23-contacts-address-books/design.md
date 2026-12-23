## Storage
`address_books(id, household_id, owner_id NULL, name, color, source, agent_access, is_default,
position, created_by, account_id, remote_id, read_only, synced_at, sync_error, timestamps)`. The
external columns exist now so the later `contacts-external` change only adds sync state. One
default book per space, made on first use: the Family's "Family", and a member's "Personal".
`address_book_hidden(address_book_id, user_id)` stores what a member hides.

`contacts.address_book_id` is required (cascade on delete). `contacts.owner_id` is new and
always equals the book's owner, as for events and calendars, so visibility uses
`Viewer::sql("owner_id")` directly. Moving a book or a contact between spaces updates it. The UID
index moves from `(household_id, uid)` to `(address_book_id, uid)`.

Migration backfill: a Family default book per household with agent access `read` (agents could
only read contacts until now); every existing contact moves into it.

## Fields
Columns for the single fields: `prefix, given_name, middle_name, family_name, suffix, nickname,
phonetic_given, phonetic_family, job_title, department`. `name` stays: it is the display name
(vCard `FN`), built from the structured name when the client sends none.

Multi-value fields are JSONB lists, so labels and order round-trip:
- `phones`, `emails`, `urls`: `[{label, value}]`
- `addresses`: `[{label, street, locality, region, postal_code, country}]`
- `ims` (messaging and social): `[{label, service, value}]`
- `related`: `[{label, name, contact_id?}]`
- `dates`: `[{label, date}]` (year 1604 means no year, as for birthdays)

Labels are free text. The app offers the common ones (home, work, mobile, iPhone, main, fax,
pager, other, anniversary, spouse, child…) and lets a member type their own. The first item of a
list is the preferred one. The backfill turns the old string arrays into `{label: "", value}`, and
the old free-form address into one address with everything in `street`.

`tags` keeps its name and becomes the contact's groups (vCard `CATEGORIES`).

`user_id` links a contact to a household member (`ON DELETE SET NULL`), at most once per book.

## Photos
`contact_photos(contact_id PK, bytes, etag, updated_at)`. On upload the server decodes the image
(any format `image` reads, HEIC through `heif.rs`), crops it to a centered square, resizes it to
at most 512 px and stores a JPEG. A separate table keeps list queries light; `Contact.has_photo`
and `photo_etag` tell the app whether to load `/contacts/{id}/photo` and when the cache is stale.
vCard import and export carry the photo inline (base64), which CardDAV needs later anyway.

## Permissions
A member sees the books of the spaces they can see (`Viewer`) and manages those of their own
space. Family books are managed (created, renamed, recolored, agent access, moved, deleted) by
the owner and admins only. Every member still adds, edits and deletes contacts in them and can
hide them. Core functions take a `manager` flag (role ≥ admin) from the route, as calendars do. A
default book can't be deleted or moved. A `read_only` book (later, for external sources) refuses
every write.

## Agent access
Agent tools see only contacts in books with `read` or `write`. `add_contact` and
`update_contact` need `write` on the book. They name a book by name or id, else use the Family
default book, or the member's own default book when `private` is set. New books default to `read`.

## Extras
- **Duplicates**: contacts in books the member can write that share a normalized email
  (lowercase) or phone (digits only, last 9 digits), or whose names have a trigram similarity
  of at least 0.8. They are grouped with union-find in Rust over the candidate pairs SQL returns.
- **Merge** `POST /contacts/merge {keep, merge[]}`: all contacts must be in the same writable
  book. The kept contact keeps its single fields and fills the empty ones from the others. List
  fields are combined without duplicates. Groups are unioned. The photo is the kept one's, else
  the first other's. Notes are joined. `people.contact_id` (Photos) and `related.contact_id`
  pointing at merged contacts are repointed to the kept one, and the merged contacts are deleted,
  all in one transaction.
- **Copy / move** `POST /contacts/{id}/copy|move {address_book_id}`: the target must be writable.
  A copy gets a new id and UID; a move keeps the UID unless the target has it already.
- **Share**: `GET /contacts/{id}/vcard` returns one vCard 3.0 with its photo. The app saves it,
  or uses the system share sheet when there is one. The QR code holds the same vCard without the
  photo, so it stays scannable, and is drawn by the `qrcode` package in the app.

## Birthdays and activity
`birthday_items` takes the `Viewer`. It leaves out contacts of books the viewer can't see or
has hidden. `activity` checks the contact is visible first.

## Photos people
Linking a Photos person to a contact checks the contact is visible to the member.

## Member removal
A removed member's books are deleted with their contacts; contacts linked to them lose the link.
