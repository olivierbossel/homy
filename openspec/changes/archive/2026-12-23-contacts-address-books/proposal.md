## Why
Contacts is one flat address book shared by the whole household, with a few plain fields. Members
want what Calendar already has: several address books, each their own or the Family's, chosen
per book for agents. They also want every field a phone's contacts app has, photos included. Later
changes (CardDAV, external address books) need the address book as the unit of sync and sharing.

## What Changes
- An `address_books` table, shaped like `calendars`: name, color, owner (a member, or none for
  Family), source (`local` for now; `carddav`, `google`, `microsoft` later), agent access (`none`,
  `read`, `write`), a default book per space, and books a member hides.
- Every contact belongs to an address book; its space follows the book. Existing contacts move
  to the Family default book. UIDs are unique per book.
- The standard vCard fields: structured name (prefix, given, middle, family, suffix), nickname,
  phonetic names, job title and department, labeled phones, emails, postal addresses, websites,
  instant messaging and social profiles, related people, dates (anniversary and custom), groups,
  and a photo.
- A contact can be linked to a household member.
- Find and merge duplicates, copy or move contacts between books, and share one contact as a
  `.vcf` file or a QR code.
- Assistant, MCP and chat tools only see books with read or write access. New tools
  `add_contact` and `update_contact` only write to books with write access.
- App: address book list (Mine and Family, colors, show/hide, settings), full contact editor with
  photo, detail card with quick actions, duplicates and merge, share, and context menus.

## Non-goals
CardDAV, device setup and external address books (later changes `carddav-server` and
`contacts-external`).

## Impact
- Migration `0080_address_books`.
- `homy-core`: `apps/contacts` (books, contacts, vCard, tools), calendar birthdays, Photos people
  (contact visibility), member removal.
- `homy-api`: contacts routes.
- App: Contacts page, core hooks and strings.
