## ADDED Requirements

### Requirement: CardDAV access
The server SHALL serve each member's visible address books over CardDAV at `/dav/addressbooks/`,
with discovery at `/.well-known/carddav` and through `addressbook-home-set` on the principal.
Clients SHALL be able to list the books, read the contacts, create, change and delete them with
ETag preconditions, and sync with `sync-collection`. Any change made in Homy (the app, the
assistant, a merge, a move, a photo) SHALL appear in the next sync. When the Contacts app is off,
the CardDAV paths SHALL answer 404 while CalDAV keeps working.

#### Scenario: Phone adds a contact
- **WHEN** a CardDAV client PUTs a new card to the Family book with `If-None-Match: *`
- **THEN** the server answers 201 with an ETag, and the contact is in every member's list

#### Scenario: Stale write
- **WHEN** a client PUTs a card with an `If-Match` ETag that is no longer current
- **THEN** the server answers 412 and the contact is unchanged

#### Scenario: Sync after an edit in Homy
- **WHEN** a member renames a contact in the app after a client synced
- **THEN** a `sync-collection` with the client's token lists that contact with a new ETag

#### Scenario: Another member's book
- **WHEN** a client asks for an address book in another member's own space
- **THEN** the server answers 404

#### Scenario: Read-only book
- **WHEN** a client PUTs a card to a read-only book
- **THEN** the server answers 403

#### Scenario: Contacts off
- **WHEN** the household turns Contacts off
- **THEN** `/dav/addressbooks/` answers 404 and the principal no longer lists an address book home

### Requirement: Contact data round trip
Properties a contacts app sends that Homy doesn't model SHALL be kept and served back, also after
the contact is changed in Homy. Homy-only fields (favorite, household member link) SHALL survive a
client's write. A card without a photo SHALL remove the contact's photo, unless it has a photo
Homy can't read.

#### Scenario: Unknown property survives an edit in Homy
- **WHEN** a client PUTs a card with `X-CUSTOM:1` and a member then changes its phone in the app
- **THEN** a GET returns the new phone and `X-CUSTOM:1`

### Requirement: Contact groups over CardDAV
Apple group cards (`X-ADDRESSBOOKSERVER-KIND:group`) SHALL map to the contacts' groups: a group
card's members get the group, others in the book lose it, and a renamed group is renamed on its
members. A group card SHALL list the book's contacts that have its group, also after groups change
in Homy.

#### Scenario: Group made on a Mac
- **WHEN** a client PUTs a group card "School" listing two contacts' UIDs
- **THEN** both contacts have the group "School" in Homy

#### Scenario: Group changed in Homy
- **WHEN** a member adds "School" to a third contact in the app
- **THEN** the next sync lists the group card with a new ETag, and its members include the third contact

### Requirement: Contacts device setup
Adding Homy to a device SHALL include the member's address books when Contacts is on: the Apple
profile SHALL carry a CardDAV account next to the CalDAV one, under one app password, and the
Android "Homy" account SHALL sync the phone's contacts both ways, one group per address book.

#### Scenario: Apple profile with contacts
- **WHEN** a member with Calendar and Contacts on opens a profile link
- **THEN** the profile has a CalDAV and a CardDAV account for their email and one new app password

#### Scenario: Contacts only
- **WHEN** Calendar is off and Contacts is on
- **THEN** the profile link can be made from Contacts and has only the CardDAV account

#### Scenario: Android contacts
- **WHEN** a member adds Homy contacts on Android
- **THEN** the Homy account syncs their address books, and contacts edited in the phone's contacts app sync back

### Requirement: Contacts device setup offer
When Contacts is on and the device can add contacts, the Contacts page SHALL offer it once. The
member SHALL be able to dismiss it, and the Contacts Sync dialog SHALL always offer it with the
server address, the username and app passwords.

#### Scenario: Dismiss
- **WHEN** the member dismisses the offer
- **THEN** it doesn't come back on that device
