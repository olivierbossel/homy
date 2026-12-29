# calendar Specification

## Purpose
Gives a household its calendars: events, reminders, guests and meeting links, who may see and
change them, and sync with devices, calendar apps and outside accounts.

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
Events SHALL be created in the calendar or the space the member picks, else in the default calendar of
the space their new items go to (their own unless they chose Family). Each member SHALL have their own private calendar feed, containing the events of the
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
Each calendar SHALL have an agent access level: none, read or write (write by default for a new
calendar). The assistant, the MCP endpoint and chat channels SHALL only read events of calendars
with read or write access, and SHALL only create, change or delete events in calendars with write
access.

#### Scenario: New calendar
- **WHEN** a member creates a calendar without choosing its agent access
- **THEN** agents can read, add and change its events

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

### Requirement: Device setup offer
When Calendar is on and the device can add calendars, the Calendar page SHALL offer it once. The
member SHALL be able to dismiss the offer, and the Sync dialog SHALL always offer it.

#### Scenario: Dismiss
- **WHEN** the member dismisses the offer
- **THEN** it doesn't come back on that device

### Requirement: External calendar accounts
A member SHALL bring calendars of a CalDAV, Google or Microsoft account only through a connected
account with the calendar service, or subscribe to an `.ics` link:
- Calendar's "New calendar" SHALL offer On Homy, a subscription, or "From a connected account",
  which lists the member's accounts that have calendars and links to Settings → Connected accounts
  to connect one.

#### Scenario: Wrong password
- **WHEN** a member connects an account for calendars with a password the CalDAV server refuses
- **THEN** Homy answers a validation error and stores nothing

#### Scenario: Pick calendars
- **WHEN** a member has connected an account with calendars and picks it under "From a connected
  account"
- **THEN** they see its calendars, which ones are already in Homy, and add any of them as Mine,
  or as Family if they are the owner or an admin

#### Scenario: No account yet
- **WHEN** a member with no connected calendar account picks "From a connected account"
- **THEN** Homy says so and offers "Connect an account", which opens Settings → Connected accounts

#### Scenario: Provider not set up
- **WHEN** the server has no OAuth app for Google or Microsoft
- **THEN** Connected accounts doesn't offer that sign-in, and Calendar has no sign-in of its own
  to start

#### Scenario: Private networks off
- **WHEN** the installation doesn't allow private networks and a member connects a CalDAV
  server or an `.ics` link on one
- **THEN** Homy refuses it, and an existing account on one stops syncing with that error

#### Scenario: Installation sign-in clients
- **WHEN** the server has no Google or Microsoft variables but an admin registered that
  provider in Connected services
- **THEN** calendars sign in with that client, and its Microsoft tenant

#### Scenario: Sign in with Google or Microsoft
- **WHEN** a member finishes signing in on the provider's page from Connected accounts with the
  calendar service
- **THEN** the account is stored and its calendars can be picked in Calendar; the sign-in state
  works once and expires after 15 minutes

### Requirement: Calendar accounts belong to their member
A calendar account and its encrypted credentials SHALL belong to the member who connected it; only
they SHALL list, sync or remove it. Signing in again and disconnecting SHALL happen in Settings →
Connected accounts. Calendar SHALL have no connect form or route of its own.

#### Scenario: Someone else's account
- **WHEN** a member asks for, syncs or deletes another member's account
- **THEN** Homy answers 404

#### Scenario: Sign in again
- **WHEN** an account asks to sign in again
- **THEN** its calendar's sheet says so and "Sign in again in Connected accounts" opens Settings →
  Connected accounts

#### Scenario: Old connect route
- **WHEN** a client posts a CalDAV account to `/api/calendar/accounts/caldav`
- **THEN** the server refuses it and nothing is saved

### Requirement: External calendar sync
External events SHALL be stored as Homy events and synced both ways: local changes are sent
first, then the service's changes are read, and the service wins a conflict. Sync SHALL run
every 15 minutes, when the member opens their calendars, and on request.

#### Scenario: Edit in Homy
- **WHEN** a member creates, changes or deletes an event of a writable external calendar, in the
  app, from a device or through the assistant
- **THEN** the change reaches the service on the next sync

#### Scenario: Edit on the service
- **WHEN** an event changes or is deleted on the service
- **THEN** Homy shows the change after the next sync

#### Scenario: Sync error
- **WHEN** a sync fails
- **THEN** the calendar keeps its events and its settings show the error; when the service asks
  to sign in again, the settings offer it

#### Scenario: Disconnect
- **WHEN** a member disconnects an account
- **THEN** its calendars and their events leave Homy, and nothing changes on the service

### Requirement: Read-only calendars
`.ics` subscriptions and calendars the service doesn't let the member write SHALL be read only:
the API, CalDAV and the assistant refuse to change their events, and the app shows their events
without edit actions and leaves them out of the calendar choice for new events.

#### Scenario: Change a subscription's event
- **WHEN** someone tries to change an event of an `.ics` subscription
- **THEN** Homy refuses, and the app shows the event as read only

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

### Requirement: Colors of calendars
Events SHALL show the color of their calendar, and the icon of its space when several spaces are selected and it is not the member's own. The panel of calendars SHALL list them under the name
of the space each is in, Mine first, then Family, then the others. Family's default
calendar SHALL be made blue, a member's own violet, and a shared space's in the color the fewest calendars of the household have, and the form for a new one SHALL start on the color the
fewest of the calendars the member sees have.

#### Scenario: Grouped by space
- **WHEN** a member with Mine and Family selected opens Calendar
- **THEN** the panel lists their own calendars under "Mine" and the household's under "Family"

#### Scenario: Default color
- **WHEN** a household is created
- **THEN** its Family calendar and the owner's own are blue and violet

#### Scenario: A new one
- **WHEN** a member whose calendars are violet and blue adds one
- **THEN** the form starts on a color neither has

#### Scenario: Which calendar
- **WHEN** a member opens a day with an event
- **THEN** the event's row has its calendar's color and name

#### Scenario: Bills and renewals
- **WHEN** a member with Mine and Family selected looks at a day with a Family bill and a subscription of their own
- **THEN** the bill has Family's icon and the subscription has none

### Requirement: Event search
`GET /api/events/search` SHALL find events whose title and place hold every word asked, whatever case and accents, among
those the calendar shows the member: their selected spaces without the calendars they hid, and what they are invited to
and didn't decline. Each event SHALL come once, at its next occurrence or else its last, the coming ones first.

#### Scenario: A repeating event
- **WHEN** a member searches "yoga" and a weekly "Yoga" began last year
- **THEN** it is found once, at its next occurrence

#### Scenario: Another member's event
- **WHEN** a member searches for the title of a private event of another member
- **THEN** nothing is found

### Requirement: Day, week and month views
The Calendar page SHALL show a day, a week from Monday or a month, chosen beside its title, and SHALL
remember the last view on the device. The previous and next controls SHALL move by what is shown, and
Today SHALL come back to the current day. Day and Week SHALL place events at their hours, side by side
when they overlap, with all-day items above them. Where seven columns don't fit, the week SHALL be a
list of its days.

#### Scenario: Week view
- **WHEN** a member picks Week
- **THEN** the seven days of the selected day's week show, with each event at its hours, and one click
  opens an event

#### Scenario: Come back
- **WHEN** a member who picked Week opens Calendar again on the same device
- **THEN** it opens on Week

#### Scenario: One day of the week
- **WHEN** a member picks a day's name in Week
- **THEN** that day shows alone in Day

#### Scenario: Phone
- **WHEN** a member opens Week on a phone
- **THEN** the days are one under the other, with their events in words, and the page doesn't scroll
  sideways

### Requirement: Add an event from free time
In Day and Week, a click on free time SHALL open a new event at that day and half hour, one hour long.
With a mouse or a pen, a drag over free time SHALL open a new event that starts and ends where the drag
did, by quarters of an hour and at least half an hour long, and SHALL show its times meanwhile. Escape
SHALL give up the drag. With the keyboard, each day SHALL be one control that opens a new event on it at
9:00.

#### Scenario: Click at two o'clock
- **WHEN** a member clicks Tuesday at 14:00
- **THEN** the new event starts on that Tuesday at 14:00 and ends at 15:00

#### Scenario: Drag from two to a quarter to four
- **WHEN** a member drags on Tuesday from 14:00 down to 15:45
- **THEN** the new event starts on that Tuesday at 14:00 and ends at 15:45

#### Scenario: Drag upward
- **WHEN** a member presses at 13:30 and drags up to 12:15
- **THEN** the new event starts at 12:15 and ends at 14:00

#### Scenario: Past what is shown
- **WHEN** a member holds a drag at the bottom of the hours
- **THEN** the hours scroll, down to midnight

#### Scenario: Change of mind
- **WHEN** a member presses Escape during a drag
- **THEN** no event opens

### Requirement: The side panel stays in view
On a computer, the panel beside the calendar SHALL stay in view while the page scrolls, clear of the page
bar, and SHALL scroll by itself when it is taller than the window.

#### Scenario: Scrolled down
- **WHEN** a member scrolls the Calendar page down
- **THEN** the selected day's list and the calendars are still beside the calendar

### Requirement: An event keeps its length when its day changes
In the event form, another start date SHALL move the end date by as many days.

#### Scenario: Earlier day
- **WHEN** a member changes the date of a new one-hour event from the 28th to the 15th
- **THEN** it ends on the 15th

### Requirement: Context menus in the calendar
In Day, Week, Month and the day's list, an item SHALL open a context menu that opens it and tells its
space. For an event, the menu SHALL also join its meeting and open its place when it has them, duplicate it
and copy it. For an event in a calendar the member can change, it SHALL also move it to another calendar,
delete it, after asking, and, when it repeats, skip that occurrence. The free time of Day and Week, a day of
Month and a day's heading SHALL open a menu that adds an event in each calendar the member can write to, by
space, adds an all-day event, pastes the copied event, shows the day or the week, and shows or hides
calendars.

#### Scenario: Delete from the month
- **WHEN** a member right-clicks an event in Month, picks Delete and confirms
- **THEN** the event leaves the calendar

#### Scenario: Skip one occurrence
- **WHEN** a member picks "Skip this one" in the menu of a weekly event
- **THEN** only that occurrence leaves the calendar

#### Scenario: Add on a day
- **WHEN** a member opens the menu of a day in Month, by right click or with Shift+F10, and picks
  New event in Personal
- **THEN** the new event starts on that day

#### Scenario: An event the member can't change
- **WHEN** a member opens the menu of an event they are only invited to
- **THEN** Skip, Move and Delete are not offered

#### Scenario: Add at a time
- **WHEN** a member right-clicks Wednesday at 14:30 in Week and picks New event in Work
- **THEN** the new event starts on Wednesday at 14:30, in the calendar Work

#### Scenario: Paste an event with guests
- **WHEN** a member copies a weekly event that has guests and pastes it on Thursday at 14:00
- **THEN** one event as long as the original starts then, without guests, and nobody is notified

#### Scenario: Duplicate
- **WHEN** a member duplicates an event
- **THEN** the form of a new event opens with the same details, and nothing is added until they save it

#### Scenario: Move to another calendar
- **WHEN** a member moves a repeating event to another calendar
- **THEN** the whole series is in that calendar

### Requirement: Double-click in Month
In Month, a double-click on a day SHALL open a new event on that day. On an item of the day, it SHALL open
that item.

#### Scenario: A new event on a day
- **WHEN** a member double-clicks a free part of the 14th
- **THEN** a new event opens, on the 14th

#### Scenario: On an event
- **WHEN** a member double-clicks an event in Month
- **THEN** that event opens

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

### Requirement: Share an event or a default calendar in Homy
Sharing an event SHALL move it, with its whole series, to the default calendar of the space of the
people picked, made when missing. A default calendar SHALL be shareable like any other; the space it
leaves SHALL get a new, empty default calendar.

#### Scenario: Share one event
- **WHEN** a member shares an event of their own calendar with Marc
- **THEN** Marc sees the event, and none of the member's other events

### Requirement: Delete a link that is over
The member who made a link to calendars, or a household manager, SHALL be able to delete it for good once it
no longer works. A link that still works SHALL be stopped first.

#### Scenario: Still working
- **WHEN** a member asks to delete a link that works
- **THEN** the system refuses, and the link still works

#### Scenario: Stopped
- **WHEN** a member deletes a link they stopped
- **THEN** no list of links shows it any more

### Requirement: An event opens to be read
Opening an event SHALL show what it is about without any field to change: its days and hours, calendar,
repetition, place, meeting, reminders, guests and notes. Members who can change it SHALL reach its form
with Edit. Cancel SHALL go back to the view and forget what was typed. A new event SHALL open on its form.

#### Scenario: Read, then edit
- **WHEN** a member clicks an event of their calendar
- **THEN** its details are shown, and Edit opens its form

#### Scenario: One occurrence of a series
- **WHEN** a member opens the third occurrence of a weekly event
- **THEN** the view shows the day of that occurrence

#### Scenario: An event that can't be changed
- **WHEN** a member opens an event of a subscription, or one they are only invited to
- **THEN** its details are shown, without Edit or Delete

### Requirement: Tasks in the calendar
When Todo is on, the calendar SHALL show the open tasks that have a due date, on their day and at their time, of the
lists of the selected spaces. A click SHALL open the task in Todo. The member SHALL be able to hide them, on each
device. Tasks SHALL NOT be in calendar feeds, CalDAV or links to calendars.

#### Scenario: Hide them
- **WHEN** a member unticks "Show tasks" in the calendar's Options menu
- **THEN** no task shows, also after a reload

#### Scenario: Todo is off
- **WHEN** the household turned Todo off
- **THEN** the calendar shows no task and offers no "Show tasks"
