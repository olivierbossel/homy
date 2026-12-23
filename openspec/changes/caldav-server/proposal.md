## Why
Members want their Homy calendars in the calendar apps they already use (iPhone, Mac, Android with
a CalDAV client, Thunderbird), able to read and edit them, with reminders that ring on the phone.
The read-only ICS feed can't do that.

## What Changes
- A CalDAV server at `/dav/` (discovery at `/.well-known/caldav`): the member's calendars
  (Family and their own) as collections, events as calendar objects. It supports PROPFIND,
  REPORT (calendar-query, calendar-multiget, sync-collection), GET, PUT and DELETE with ETags,
  MKCALENDAR and PROPPATCH (name, color).
- Clients sign in with the member's email and an **app password**: a token that only works for
  CalDAV, created and revoked in Calendar → Sync.
- Events keep what calendar apps send (alarms, attendees, app-specific fields) and support
  changed occurrences of a series (RECURRENCE-ID).
- Reminders: minutes before an event, with defaults per calendar. They are written as VALARMs, so
  devices ring them, and they are sent to the member's linked chats.
- App: a "Sync with your devices" dialog (CalDAV address, user name, app passwords, and the
  existing feed link) and reminders in the event sheet.

## Non-goals
Scheduling (invites, iTIP), automatic device setup, external calendars: later changes.

## Impact
- Migration `0051_caldav`.
- `homy-core`: `calendar::dav` (objects and sync), `calendar::reminders`, ICS parse/write,
  `auth` app passwords.
- `homy-api`: `routes/dav.rs`, the reminder scheduler, app password routes.
- App: Calendar page and core hooks.
