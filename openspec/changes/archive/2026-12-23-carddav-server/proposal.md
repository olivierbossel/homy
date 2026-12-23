## Why
Address books live in Homy, but phones and computers can't see them: members still type contacts
twice, or keep them in Google or iCloud instead. Calendar already speaks CalDAV and sets devices up
in one tap; contacts should work the same way, through the same account.

## What Changes
- CardDAV at `/dav/addressbooks/`: the member's visible address books, contacts as `<name>.vcf`,
  `addressbook-multiget`, `addressbook-query` and `sync-collection`, ETag preconditions, and
  discovery at `/.well-known/carddav` and through `addressbook-home-set` on the principal.
- Every change to a contact (in the app, the assistant, a merge, a photo, a move) gets a new ETag
  and shows in the next sync. A change log per address book, like `calendar_changes`.
- Round trip: properties a client sends that Homy doesn't model are kept, even after the contact
  is changed in Homy.
- Contact groups from Apple Contacts (group vCards) become the contacts' groups in Homy, and
  groups changed in Homy show in those group cards.
- App gating per path: CardDAV needs Contacts, CalDAV needs Calendar, the principal either one.
- App passwords work for both; the Contacts page creates and lists them too.
- Device setup covers contacts: the Apple profile adds a CardDAV account next to the CalDAV one
  (each when its app is on), and the Android "Homy" account gets a second sync adapter that keeps
  the phone's contacts in step, both ways.
- The Contacts page offers device setup once, dismissible, and always in its Sync dialog.

## Non-goals
External address books (`contacts-external`). Sharing a contact's photo URL (photos go inline).
CardDAV `MKCOL` of Family books (members create their own books; Family books come from the app).

## Impact
- Migration `0081_carddav` (contacts' resource name and raw vCard, group cards, change log).
- `homy-core`: `apps/contacts/dav.rs`, `calendar/profiles.rs` (both payloads).
- `homy-api`: `routes/dav.rs` (CardDAV paths and gating), contacts app passwords and profile
  routes.
- Android plugin `homy-calendar`: `ContactsSync.kt`, `Vcard.kt`, second sync service.
- Client: device hooks take what to sync; Contacts Sync dialog and offer.
