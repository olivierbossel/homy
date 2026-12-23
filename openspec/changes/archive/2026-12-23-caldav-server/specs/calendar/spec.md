## ADDED Requirements

### Requirement: CalDAV access
The server SHALL serve each member's calendars over CalDAV at `/dav/`, with discovery at
`/.well-known/caldav`. Clients SHALL be able to list the calendars, read the events, and create,
change and delete them with ETag preconditions, and to sync with `sync-collection`. A change
made anywhere in Homy SHALL appear in the next sync. When the Calendar app is off, the DAV paths
SHALL answer 404.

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
A member SHALL sign in to CalDAV with their email and an app password they create in the app.
The password SHALL be shown once and SHALL only work for CalDAV; members SHALL be able to list
and revoke their app passwords.

#### Scenario: App password on the API
- **WHEN** an app password is used as a bearer token on `/api`
- **THEN** the server answers 401

### Requirement: Calendar data round trip
Properties a calendar app sends that Homy doesn't model (attendees, app-specific fields) SHALL be
kept until the event is changed in Homy. Changed occurrences of a series (RECURRENCE-ID) SHALL
replace those occurrences in the range.

#### Scenario: One occurrence moved on the phone
- **WHEN** a client PUTs a weekly series with one occurrence moved by an hour
- **THEN** the range shows that occurrence at the new time and not at the old one

### Requirement: Reminders
Events SHALL carry reminders (minutes before the start, at most five), defaulting to their
calendar's default reminders. Reminders SHALL be written as alarms for calendar apps and sent once
to the linked chats of the event's owner, or for a Family event its creator.

#### Scenario: Reminder to a chat
- **WHEN** an event with a 15-minute reminder starts in 15 minutes and the member linked Telegram
- **THEN** the member gets one message, even if two servers check at the same time
