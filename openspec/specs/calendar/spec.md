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
