## ADDED Requirements

### Requirement: External address books
A member SHALL add address books of their connected accounts to Homy and keep them in sync both
ways:
- Google, iCloud, Fastmail, Nextcloud and other servers SHALL sync over CardDAV, and Microsoft
  accounts over Microsoft Graph.
- Each book SHALL go into a space the member can edit, their own space by default, and SHALL be
  seen like any book of that space.
- Changes made in Homy (the app, the assistant, a phone over CardDAV, a merge, a move out of the
  book, a deletion, a photo) SHALL be sent to the account at the next sync, then the account's
  changes SHALL be read. When both changed the same contact, the account's version SHALL win.
- Sync SHALL run every 15 minutes, right after a book is added, and when the member checks the
  connection. A failed sync SHALL be shown on the book, and a refused sign-in on the connection.
- A book the account doesn't let the member change SHALL be read-only in Homy.
- Group cards SHALL be read from the account; groups changed in Homy SHALL stay in Homy.

#### Scenario: Add a CardDAV address book
- **WHEN** a member connects a CardDAV server and adds its "Friends" book to their space
- **THEN** the book's contacts appear in Contacts, in a book named "Friends" only that member sees

#### Scenario: Edit in Homy
- **WHEN** a member renames a contact of a synced book in Homy
- **THEN** the next sync sends the new card to the account, which then has the new name

#### Scenario: Edit on the account
- **WHEN** a contact is deleted on the account
- **THEN** after the next sync it is gone from the book in Homy

#### Scenario: Both changed
- **WHEN** a contact was changed in Homy and on the account since the last sync
- **THEN** after the sync the book holds the account's version

#### Scenario: Microsoft contacts
- **WHEN** a member adds the contacts folder of a Microsoft connection
- **THEN** its contacts appear with their names, emails, phones, addresses, company and birthday, and a phone number added in Homy reaches Microsoft
