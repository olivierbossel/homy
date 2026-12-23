## Context
Changes 1–3 gave Homy calendars (`calendars`), a CalDAV server whose storage keeps the raw VEVENT
in `events.ics`, a change log (`calendar_changes`), and devices. External calendars reuse all of
that: they are rows of `calendars` with an `account_id`, and their events are rows of `events`.

## Decisions

### One table of accounts, credentials sealed
`calendar_accounts(provider, display, credentials, status, last_error)`. `credentials` is the
JSON of `Credentials::{Password, OAuth, Link}`, sealed with `ServerKey`, as storages are. An
account belongs to its member: only they list, sync or delete it. A Family calendar from an
account is still synced with that member's credentials. When the member leaves, their accounts
go and so do those calendars.

### Events stay ordinary events
A synced event is an `events` row with `remote_href` and `remote_etag`. It is written through
the same `dav::put_in` path the CalDAV server uses, so recurrence, overrides, reminders and the
change log behave the same.

### Push then pull, provider wins
- A trigger sets `remote_dirty` on any local insert or update.
- A delete leaves a tombstone in `calendar_remote_deletes`.
- The sync job sets `homy.syncing = 'on'` for its own transaction, so its writes don't mark
  anything dirty.
- Each sync first sends dirty events (PUT with `If-Match`) and tombstones (DELETE), then pulls.
- On a 412, the push is dropped and the pull brings the service's version.
- The pull compares each ETag; unknown or changed objects are fetched and written; missing ones
  are deleted.
This is simple and correct for household-sized calendars. Sync-collection tokens are an
optimisation for later.

### Providers
- **CalDAV**:
  - Discovery: `current-user-principal`, then `calendar-home-set`, falling back to
    `/.well-known/caldav`.
  - Listing uses PROPFIND; data uses `calendar-query` / `calendar-multiget`.
  - Writability comes from `current-user-privilege-set`.
- **Google**:
  - OAuth with PKCE.
  - The calendar list comes from the REST `calendarList`, which gives names, colors and access
    roles; free/busy-only calendars are left out.
  - Events go over Google's CalDAV endpoint with a bearer token, so they share the CalDAV code.
- **Microsoft**:
  - Graph has no CalDAV, so events map to and from Graph JSON.
  - The mapping covers subject, body, location, start/end with Windows time zones, all day,
    reminders, and RRULE ⇄ `patternedRecurrence`.
  - Occurrence exceptions are not mapped (non-goal).
- **ICS link**:
  - A GET with `If-None-Match`, at most 20 MB.
  - Split by UID into objects, with a hash ETag.
  - The calendar is read only.

### OAuth flow
1. `POST /calendar/oauth/{provider}/start` stores a one-use state (hashed) with the PKCE
   verifier, the redirect URI and where to return, valid 15 minutes, and returns the sign-in
   URL.
2. The provider redirects to `/api/calendar/oauth/callback`, which needs no session. It trades
   the code, stores or refreshes the account, and redirects to `return_to` with
   `calendarAccount=<id>` or `calendarError=<message>`.
- In a browser `return_to` is the app's Calendar page, which opens the calendar picker.
- In the desktop and phone apps, sign-in happens in the system browser and returns to
  `/api/calendar/oauth/done`, a small page that says to go back to Homy.
- Tokens are refreshed before expiry. A refused refresh sets the account to `reauth`, and
  settings offer "Sign in again".

### OAuth clients
`HOMY_GOOGLE_*` / `HOMY_MICROSOFT_*` come first. Otherwise Homy uses the clients an
installation admin registered for mail sign-in (`mail_oauth_clients`, with the Microsoft
tenant), so one client serves mail and calendars. It needs both redirect URIs and the calendar
permissions. `HOMY_PUBLIC_URL`, when set, replaces the app's server address in the redirect URI,
as it does for mailboxes.

### Scheduling
A loop in `homy-api` runs every minute. It syncs calendars that have changes to send or that
weren't synced for 15 minutes (50 at a time). Listing calendars also triggers a background sync
of the member's calendars older than 3 minutes.

## Risks
- **Server-side requests**: members choose the addresses the server fetches (SSRF). The
  installation's "private networks" switch, shared with storages and mailboxes, applies. When
  it is off, CalDAV and `.ics` addresses on private networks are refused when connecting and on
  each sync. Homy returns only parsed calendar data and short errors.
- **Large calendars**: the full ETag comparison costs one REPORT per sync per calendar.
  Acceptable at 15 minutes; sync tokens can come later.
