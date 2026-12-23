## Why
A household calendar has to bring people together: invite a partner, grandparents or a coach,
see who's coming, and add a video call. Homy events have no guests and no meeting links today.

## What Changes
- **Guests**: an event can have guests, household members or any email address, each with an
  answer (waiting, yes, maybe, no). The member who created the event is its organizer.
- **Members**:
  - An invited member sees the event in their calendar even when it sits in the organizer's
    own calendar.
  - The Calendar page lists their pending invitations, and they answer from the event.
- **Outside guests**:
  - When the server has SMTP (`HOMY_SMTP_URL`, `HOMY_SMTP_FROM`), Homy emails each guest an
    iMIP invitation (`METHOD:REQUEST` with the `.ics`), which mail apps show with accept /
    decline. A changed time, place or title sends an update; removing a guest or deleting the
    event sends a cancellation.
  - Each email carries a private link to a Homy page where the guest answers. The page uses a
    button (POST), so mail scanners opening links don't answer for them.
  - Emails go out through the job queue, with retries.
- **External calendars**: guests of events on Google, Microsoft and CalDAV calendars go to the
  service with the event; the service's own scheduling handles their emails.
- **Devices**: guests added in a calendar app over CalDAV are kept and invited the same way.
  Guests' answers come back in the event.
- **Meeting links**: the owner and admins turn on providers in Calendar settings:
  - Jitsi Meet (meet.jit.si or the household's own Jitsi);
  - Google Meet, through the member's Google account;
  - Microsoft Teams, through the member's Microsoft work account;
  - Zoom, through a Zoom account the member connects (`HOMY_ZOOM_CLIENT_ID/SECRET`).
  The event editor offers "Add a meeting link" with the providers that are on. The link is
  saved with the event (`CONFERENCE` and `URL` in its ICS) and shown as "Join".
- **Assistant**: `add_event` and `update_event` take `invite` (emails or member names) and
  `meeting` (a provider), on calendars agents may write.

## Non-goals
- Reading guests' reply emails (iMIP REPLY). Guests answer with the link; members answer in
  Homy.
- The CalDAV scheduling inbox (RFC 6638): invited members see invitations in the Homy app, not
  in their device's invitation list.
- Free/busy lookups.

## Impact
- Migration `0054_calendar_scheduling`.
- `homy-core`:
  - new `mail.rs` (lettre, SMTP);
  - `calendar/scheduling.rs` (guests, iMIP, answers);
  - `calendar/meetings.rs`;
  - `ics.rs` (ORGANIZER, ATTENDEE, CONFERENCE);
  - Calendar app settings;
  - assistant tools.
- `homy-api`: guest, invitation, answer, meeting and settings routes; the answer page; the mail
  job.
- App: guests and meeting link in the event editor, invitations panel, Calendar settings for
  meetings, Zoom connection.
- Docs: SMTP and Zoom in `docs/self-hosting.md`.
