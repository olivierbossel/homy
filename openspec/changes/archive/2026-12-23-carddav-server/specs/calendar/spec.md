## MODIFIED Requirements

### Requirement: CalDAV access
The server SHALL serve each member's calendars over CalDAV at `/dav/`, with discovery at
`/.well-known/caldav`. Clients SHALL be able to list the calendars, read the events, and create,
change and delete them with ETag preconditions, and to sync with `sync-collection`. A change
made anywhere in Homy SHALL appear in the next sync. When the Calendar app is off, the CalDAV paths
SHALL answer 404 and the principal SHALL no longer list a calendar home; CardDAV follows the
Contacts app.

#### Scenario: Phone adds an event
- **WHEN** a CalDAV client PUTs a new event to the Family calendar with `If-None-Match: *`
- **THEN** the server answers 201 with an ETag, and the event is in every member's calendar range

#### Scenario: Stale write
- **WHEN** a client PUTs an event with an `If-Match` ETag that is no longer current
- **THEN** the server answers 412 and the event is unchanged

#### Scenario: Sync after an edit in Homy
- **WHEN** a member renames an event in the app after a client synced
- **THEN** a `sync-collection` with the client's token lists that event, with a new ETag

#### Scenario: Private calendar
- **WHEN** another member's client asks for a calendar in someone else's own space
- **THEN** the server answers 404

### Requirement: App passwords
A member SHALL sign in to CalDAV and CardDAV with their email and an app password they create in the app (from
Calendar or Contacts).
The password SHALL be shown once and SHALL only work for CalDAV and CardDAV; members SHALL be able to list
and revoke their app passwords.

#### Scenario: App password on the API
- **WHEN** an app password is used as a bearer token on `/api`
- **THEN** the server answers 401

### Requirement: Device setup
The app SHALL add the member's Homy calendars to the device's own calendar when the device
supports it: an Apple configuration profile on iOS, iPadOS and macOS, and a system account with
two-way sync on Android.

#### Scenario: Apple profile
- **WHEN** a member asks to add Homy calendars on an Apple device
- **THEN** Homy opens a one-use link to a `.mobileconfig` with a CalDAV account for their email
  and a new app password, valid for 15 minutes, plus a CardDAV account when Contacts is on

#### Scenario: Profile link used twice
- **WHEN** the profile link is opened a second time, or after it expired
- **THEN** it answers 404 and creates no app password

#### Scenario: Android account
- **WHEN** a member adds Homy calendars on Android
- **THEN** a "Homy" account appears in the system with their calendars, and edits made in any
  calendar app sync back to Homy

#### Scenario: Sign out
- **WHEN** the member signs out of the app on Android
- **THEN** the Homy account, its calendars and its contacts are removed from the phone
