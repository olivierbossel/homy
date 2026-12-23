## Context
When Homy edits an event it clears the raw VEVENT (`events.ics`) and writes the event again from
its fields. Guests and meeting links must therefore be real fields, read from ICS on the way in
(CalDAV, sync) and written on the way out.

## Decisions

### Guests are rows; the organizer is a field
- `event_attendees` holds one row per guest. Each row has `email`, `name`, an optional
  `user_id` when the email belongs to a household member, `partstat` and `notified_seq` (the
  event sequence last emailed).
- `events` gains `organizer_email`, `organizer_name`, `meeting_url` and `sequence`.
- A change to guests touches the event row. The existing triggers then log a CalDAV change and
  mark external events dirty, so devices and services follow.

### Who sees an invitation
- The range query and `get_event` also return events the member is a guest of, with a
  `my_answer` field.
- Guests other than the organizer can only answer: changes stay with whoever can write the
  calendar.
- Events of a supervised child keep the existing privacy rules.

### Sending: only for Homy calendars
- On a local calendar, a change that matters to guests bumps `sequence`. Those changes are a
  new time, title, place, repeat, meeting link, or added and removed guests.
- Each bump enqueues a `calendar.invite` job, and the job compares each guest's `notified_seq`:
  - new and changed guests get a REQUEST;
  - removed guests and deleted events get a CANCEL. The job carries the guests' addresses and
    the event's ICS, because the rows are gone.
- Members aren't emailed: Homy shows them the invitation.
- External calendars send nothing from Homy; their service schedules.

### Email
- `mail.rs` wraps lettre's async SMTP transport.
- `HOMY_SMTP_URL` is `smtp://user:pass@host:587` (STARTTLS), `smtps://…` (TLS) or
  `smtp://host:25?tls=none` for a local relay. `HOMY_SMTP_FROM` sets the sender.
- The message is multipart/alternative: a plain text part, an HTML part, and
  `text/calendar; method=REQUEST`, as Gmail, Outlook and Apple Mail expect.
- Without SMTP the editor says guests won't be emailed. Their answer link can still be copied.

### Answer link
- `/api/calendar/answer/{token}` needs no session. A GET shows the event and three buttons; a
  POST records the answer.
- The token is the guest row's id signed with the server key (`ServerKey::sign`), so nothing
  extra is stored. It stops working when the guest is removed or the event is deleted (the row
  is gone), and it answers only for guests outside the household.
- The page shows a form, so link scanners that open the link don't answer for the guest.

### Meetings
- Calendar household settings (`AppSettings`) list the enabled providers and the Jitsi address.
- `POST /calendar/meetings` creates a link for the member:
  - **Jitsi**: `<base>/Homy-<random>`.
  - **Google Meet**: the Meet REST API (`spaces.create`, scope `meetings.space.created`, now
    asked at Google sign-in) with the member's Google calendar account.
  - **Teams**: Graph `POST /me/onlineMeetings` (scope `OnlineMeetings.ReadWrite`, work and
    school accounts).
  - **Zoom**: `POST /users/me/meetings` with a Zoom account stored in `calendar_accounts`
    (provider `zoom`, no calendars), connected with the same OAuth flow.
- An account signed in before the new scopes answers "sign in again".

## Risks
- **Mail deliverability**: Homy doesn't sign DKIM. Self-hosters should use their provider's
  SMTP relay (the docs say so).
- **Device invites**: some apps also email guests when the server doesn't advertise scheduling.
  Homy doesn't advertise `calendar-auto-schedule`, so behaviour stays as today.
