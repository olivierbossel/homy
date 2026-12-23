## Why
Most households already keep calendars elsewhere: a work calendar on Microsoft 365, a personal
Google calendar, a Nextcloud server, or a school's `.ics` link. To be the household calendar,
Homy must show those next to its own and let members edit them in one place.

## What Changes
- **Accounts**: a member connects an account. External calendars are Homy calendars with a
  source; each is Mine or Family, like a local one. The sources are:
  - a CalDAV server (address, user name, password);
  - Google Calendar (OAuth sign-in);
  - Microsoft 365 / Outlook (OAuth sign-in);
  - an `.ics` link (read only).
  Credentials are encrypted with the server key.
- **Picking calendars**: after connecting, the member picks which of the account's calendars to
  add, as Mine or (owner and admins) Family.
- **Two-way sync**: external events are stored like local events, so the calendar views, the
  assistant, CalDAV and devices handle them without special cases. Edits made in Homy, from
  devices or by the assistant go back to the service.
  - Sync runs every 15 minutes, when a calendar is opened (after 3 minutes), and on "Sync now".
  - The service wins a conflict.
  - Read-only calendars (`.ics` links and calendars the service doesn't let you write) refuse
    edits everywhere.
- **Settings**: an external calendar's settings show its account, the last sync and its error,
  and offer "Sync now", "Sign in again" when the service asks for it, and "Disconnect account".
- **Server setup**:
  - The Google and Microsoft OAuth clients come from `HOMY_GOOGLE_CLIENT_ID/SECRET` and
    `HOMY_MICROSOFT_CLIENT_ID/SECRET`, or else from the clients registered for mail sign-in
    in Installation.
  - Without either, those sources show "Not set up on this server".
  - The installation's private-networks switch also covers calendar addresses.

## Non-goals
- Microsoft occurrence exceptions: a changed occurrence of a Microsoft series keeps the series'
  time.
- Live push from Google and Microsoft (webhooks).
- Sharing an account between members: each account belongs to the member who connected it.

## Impact
- Migration `0053_calendar_external`.
- `homy-core`: `calendar/providers/` (caldav, google, microsoft, feed, oauth, xml) and
  `dav::put_in`.
- `homy-api`: account, OAuth and sync routes, plus a sync loop in `main.rs`.
- `homy-api` dev dependency `reqwest`; `homy-core` dependency `quick-xml`.
- App: the new-calendar dialog sources, the remote calendar picker, the external section in
  calendar settings, and read-only events.
- Docs: `docs/self-hosting.md` (Calendar accounts), `.env.example`.
