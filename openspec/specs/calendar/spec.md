# calendar Specification

## Purpose
TBD - created by archiving change calendar. Update Purpose after archive.

## Requirements

### Requirement: Events and recurrence
Members SHALL create, edit and delete events with a time zone, an optional all-day flag, and an
optional RFC 5545 recurrence rule. The server SHALL expand recurring events within a requested
range, keep their local time across DST changes, and honour skipped occurrences.

#### Scenario: Weekly across DST
- **WHEN** an event recurs weekly on Fridays at 17:00 Europe/Zurich from 2026-10-16
- **THEN** the occurrences on 2026-10-23 and 2026-10-30 both start at 17:00 local time

#### Scenario: Skip one occurrence
- **WHEN** a member skips the 2026-10-23 occurrence
- **THEN** the range no longer contains it, and the other occurrences remain

### Requirement: Money dates on the calendar
The calendar range SHALL include open invoice due dates and active subscription renewals and
cancel-by deadlines as all-day items linked to their records.

#### Scenario: Bill due
- **WHEN** an open invoice from Swisscom is due on 2026-12-31
- **THEN** the range containing that day has an `invoice` item on 2026-12-31 that references it

### Requirement: ICS import and private feed
The server SHALL import ICS files, upserting events by UID. It SHALL publish a private ICS feed
reachable with a secret token, which members can rotate or revoke.

#### Scenario: Re-import updates
- **WHEN** the same ICS file is imported twice, the second time with a changed SUMMARY
- **THEN** the event count is unchanged and the title is updated

#### Scenario: Feed access
- **WHEN** the feed URL is fetched with the current token
- **THEN** it returns `text/calendar` with the household's events
- **AND** after rotation, the old token returns 404

### Requirement: Calendar feeds follow enabled apps
The calendar range and the private ICS feed SHALL include bill due dates only when Invoices is on,
subscription renewals only when Subscriptions is on, and birthdays only when Contacts is on.

#### Scenario: Invoices off
- **WHEN** Invoices is off and a member opens the calendar
- **THEN** no bill due dates are shown

### Requirement: Private events and per-member feeds
Events SHALL be created in the default Family calendar unless the member picks a calendar or their
own space. Each member SHALL have their own private calendar feed, containing the events of the
calendars they can see and Family events for the apps they have on.

#### Scenario: Feeds differ per member
- **WHEN** two members each have a private event and a Family event exists
- **THEN** each member's feed contains their own private event and the Family event, and not the other member's

### Requirement: Calendars
Members SHALL be able to create several calendars, each with a name, a color and a space: their
own or the Family's. Every event SHALL belong to one calendar and be visible to whoever can see
that calendar. Each space SHALL have a default calendar, used when an event names a space but no
calendar; a default calendar SHALL NOT be deleted. Deleting a calendar SHALL delete its events.

#### Scenario: Private calendar
- **WHEN** a member creates a calendar in their own space and adds an event to it
- **THEN** another adult member does not see the calendar or the event, and opening the event answers 404

#### Scenario: Event by space
- **WHEN** a client creates an event with `space: family` and no calendar
- **THEN** the event is in the household's default Family calendar

#### Scenario: Delete the default
- **WHEN** a member deletes a default calendar
- **THEN** the server answers 400

### Requirement: Who manages calendars
Every member SHALL be able to create, change and delete calendars in their own space. Only the
owner and admins SHALL create, change, delete or move Family calendars; every member SHALL still
see Family calendars and add, change and delete events in them.

#### Scenario: Member adds a Family calendar
- **WHEN** a member who is not an admin creates a calendar in the Family space
- **THEN** the server answers 403

#### Scenario: Member adds their own calendar
- **WHEN** a member creates a calendar in their own space
- **THEN** it is created and only they see it

### Requirement: Hidden calendars
A member SHALL be able to hide a calendar from their own view; the calendar range SHALL leave out
hidden calendars for that member only.

#### Scenario: Hide a Family calendar
- **WHEN** a member hides the Family calendar
- **THEN** its events leave their calendar range but stay in the other members'

### Requirement: Agent access per calendar
Each calendar SHALL have an agent access level: none, read or write (read by default). The
assistant, the MCP endpoint and chat channels SHALL only read events of calendars with read or
write access, and SHALL only create, change or delete events in calendars with write access.

#### Scenario: Calendar closed to agents
- **WHEN** a calendar has agent access none and an agent lists the calendar range over MCP
- **THEN** its events are not in the result

#### Scenario: Read-only calendar
- **WHEN** an agent calls `add_event` for a calendar with read access
- **THEN** the call fails and no event is created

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

### Requirement: Device setup
The app SHALL add the member's Homy calendars to the device's own calendar when the device
supports it: an Apple configuration profile on iOS, iPadOS and macOS, and a system account with
two-way sync on Android.

#### Scenario: Apple profile
- **WHEN** a member asks to add Homy calendars on an Apple device
- **THEN** Homy opens a one-use link to a `.mobileconfig` with a CalDAV account for their email
  and a new app password, valid for 15 minutes

#### Scenario: Profile link used twice
- **WHEN** the profile link is opened a second time, or after it expired
- **THEN** it answers 404 and creates no app password

#### Scenario: Android account
- **WHEN** a member adds Homy calendars on Android
- **THEN** a "Homy" account appears in the system with their calendars, and edits made in any
  calendar app sync back to Homy

#### Scenario: Sign out
- **WHEN** the member signs out of the app on Android
- **THEN** the Homy account and its calendars are removed from the phone

### Requirement: Device setup offer
When Calendar is on and the device can add calendars, the Calendar page SHALL offer it once. The
member SHALL be able to dismiss the offer, and the Sync dialog SHALL always offer it.

#### Scenario: Dismiss
- **WHEN** the member dismisses the offer
- **THEN** it doesn't come back on that device
