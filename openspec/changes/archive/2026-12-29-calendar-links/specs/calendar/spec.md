## ADDED Requirements

### Requirement: Links to calendars
The system SHALL let a member who is not a guest make one link to one or several calendars they see,
that anyone holding it can open without an account. A link MAY expire, MAY ask for a password and
MAY forbid saving the events. The member
MAY give it a name, which visitors and the lists of links show in place of the names of its calendars. The member SHALL be able to copy the link again and stop it; a
household manager SHALL be able to see and stop every link. A link made by a member whose uploads
need approval SHALL work only once a guardian approves it.

#### Scenario: Two calendars in one link
- **WHEN** a member shares the calendars School and Club by link
- **THEN** a visitor sees the events of both, and those of no other calendar

#### Scenario: A password first
- **WHEN** a visitor opens a link with a password
- **THEN** they see neither the events, the name of the link nor the names of the calendars until they
  give it

#### Scenario: A name of its own
- **WHEN** a member names a link "Season dates"
- **THEN** visitors see that name at the top, and the lists of links show it with its calendars

#### Scenario: Stopped
- **WHEN** the member stops the link
- **THEN** opening it says the link doesn't work

#### Scenario: A child's link
- **WHEN** a child makes a link
- **THEN** it doesn't work until a guardian approves it in Shared links

### Requirement: What a link to calendars shows
A link SHALL show the events of its calendars as its creator can see them now, whichever calendars
and spaces they hide in their own view. A calendar SHALL leave the link once it is deleted or its
creator can no longer see it, and the link SHALL stop working when none is left, when its creator
leaves the household or can't use Calendar. Visitors SHALL be able to see the events by month, week
and day and, when the link allows it, save them as an `.ics` file. They SHALL never get guests,
reminders, bills, renewals or birthdays, and SHALL get notes and meeting links only when the link
includes them.

#### Scenario: Private notes
- **WHEN** a link doesn't include notes
- **THEN** neither the page nor the `.ics` file has the notes or the meeting link of an event

#### Scenario: A calendar the creator hides
- **WHEN** the creator hides a shared calendar in their own view
- **THEN** the link still shows its events

### Requirement: Changes through a link to calendars
A link to calendars SHALL only show them unless the member who makes it lets people add, change and
delete events; that option SHALL be off by default. With it, visitors SHALL be able to add events to
the link's calendars, change them, skip an occurrence and delete them, only in calendars that aren't
read-only and that the link's creator can change at that time. They SHALL NOT be able to invite
guests or set a meeting link, and what they don't see of an event SHALL stay as it is. The lists of
links SHALL say which links let people make changes.

#### Scenario: Off by default
- **WHEN** a member makes a link without touching the option
- **THEN** visitors see no way to change events, and the server refuses it

#### Scenario: A visitor moves an event
- **WHEN** a visitor changes the time of an event through a link that allows it
- **THEN** the household sees the new time, and the event keeps its guests, notes and reminders

#### Scenario: A rule that never ends its work
- **WHEN** a visitor sends an event that repeats every second
- **THEN** the server refuses it
