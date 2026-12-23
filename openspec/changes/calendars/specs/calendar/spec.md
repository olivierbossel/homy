## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: Private events and per-member feeds
Events SHALL be created in the default Family calendar unless the member picks a calendar or their
own space. Each member SHALL have their own private calendar feed, containing the events of the
calendars they can see and Family events for the apps they have on.

#### Scenario: Feeds differ per member
- **WHEN** two members each have a private event and a Family event exists
- **THEN** each member's feed contains their own private event and the Family event, and not the other member's
