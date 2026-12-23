## ADDED Requirements

### Requirement: Event guests
An event SHALL have guests: household members or email addresses, each with an answer
(needs-action, accepted, tentative, declined). The member who creates the event SHALL be its
organizer. Only members who can change the event SHALL change its guests.

#### Scenario: Invite a member
- **WHEN** a member invites another member to an event in their own calendar
- **THEN** the invited member sees the event in their calendar and in their pending invitations,
  and can answer it

#### Scenario: Answer as a member
- **WHEN** an invited member answers yes, maybe or no
- **THEN** the organizer sees that answer on the guest, and the event's ICS carries it

#### Scenario: Not a guest
- **WHEN** a member who is neither a guest nor able to see the calendar asks for the event
- **THEN** Homy answers 404

### Requirement: Email invitations
When the server has SMTP, Homy SHALL email outside guests of events on Homy calendars:
- an iMIP REQUEST when they are added or when the time, title, place, repeat or meeting link
  changes;
- an iMIP CANCEL when they are removed or the event is deleted.
Each email SHALL carry a private answer link.

#### Scenario: New guest
- **WHEN** a member adds `bea@example.com` to an event
- **THEN** Bea receives an email with a `text/calendar; method=REQUEST` part and an answer link

#### Scenario: Answer link
- **WHEN** the guest opens the link
- **THEN** a page shows the event with yes, maybe and no buttons; opening it alone records
  nothing, and pressing a button records the answer

#### Scenario: Removed guest
- **WHEN** a guest is removed or the event is deleted
- **THEN** they receive a CANCEL and their answer link stops working

#### Scenario: No SMTP
- **WHEN** the server has no SMTP
- **THEN** guests are saved without emails and the editor says so

#### Scenario: External calendar
- **WHEN** guests are added to an event on a Google, Microsoft or CalDAV calendar
- **THEN** Homy sends no email and passes the guests to the service with the event

### Requirement: Meeting links
The owner and admins SHALL choose which meeting providers members can use: Jitsi Meet, Google
Meet, Microsoft Teams and Zoom. A member SHALL add a meeting link to an event from the providers
that are on and that their accounts allow, and the link SHALL be saved with the event and shown
as "Join".

#### Scenario: Jitsi link
- **WHEN** Jitsi is on and a member adds a Jitsi link
- **THEN** the event gets a unique room address on the household's Jitsi server

#### Scenario: Provider off
- **WHEN** a provider is off
- **THEN** it isn't offered and creating a link with it is refused

#### Scenario: Account needed
- **WHEN** a member picks Google Meet, Teams or Zoom without a connected account for it
- **THEN** Homy asks them to connect one

### Requirement: Assistant invitations
The assistant's `add_event` and `update_event` tools SHALL accept guests (`invite`) and a meeting
provider (`meeting`), on calendars agents may write.

#### Scenario: Invite through the assistant
- **WHEN** the assistant adds an event with `invite: ["bea@example.com"]` on a write calendar
- **THEN** the event has Bea as a guest and she is emailed as if a member had invited her
