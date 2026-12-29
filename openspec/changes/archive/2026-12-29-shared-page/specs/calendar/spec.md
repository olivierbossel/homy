## MODIFIED Requirements

### Requirement: Links to calendars
The system SHALL let a member who is not a guest make one link to one or several calendars they see,
that anyone holding it can open without an account. A link MAY expire, MAY ask for a password and
MAY forbid saving the events. The member
MAY give it a name, which visitors and the lists of links show in place of the names of its calendars. The member SHALL be able to copy the link again, change it and stop it; a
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
- **THEN** it doesn't work until a guardian approves it on the Shared page

#### Scenario: Changed
- **WHEN** a member changes the name, the end, the password, what it allows or the calendars of a link
- **THEN** its address stays the same, and visitors get what it now allows

#### Scenario: A child opens a link further
- **WHEN** a child adds calendars to a link, lets visitors do more, removes its password or its end
- **THEN** the link waits for a guardian again

## ADDED Requirements

### Requirement: Delete a link that is over
The member who made a link to calendars, or a household manager, SHALL be able to delete it for good once it
no longer works. A link that still works SHALL be stopped first.

#### Scenario: Still working
- **WHEN** a member asks to delete a link that works
- **THEN** the system refuses, and the link still works

#### Scenario: Stopped
- **WHEN** a member deletes a link they stopped
- **THEN** no list of links shows it any more
