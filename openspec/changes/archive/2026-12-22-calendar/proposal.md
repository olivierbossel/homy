# Proposal

## Why

The household's time and its money are linked: bills fall due, subscriptions renew, notice periods
end. Homy needs a shared family calendar that shows these alongside ordinary events, imports what
families already have (ICS files from schools, clubs and other calendars), and publishes a private
feed so phones can subscribe to it.

## What Changes

- **Events:**
  - title, start and end, all-day flag, IANA time zone, location, notes
  - optional recurrence as an RFC 5545 `RRULE` (daily, weekly, monthly or yearly, with interval,
    count or until, and BYDAY), plus skipped dates (`EXDATE`)
- **`GET /events?from&to&tz`** expands recurrences within the range. Next to the events it
  returns virtual all-day items:
  - due dates of open invoices
  - renewals and cancel-by deadlines of active subscriptions
- **Endpoints:** create, get, update and delete an event, and skip one occurrence.
- **ICS:**
  - `POST /events/import` takes an `.ics` file and upserts events by `UID`
  - private feed:
    - `POST /calendar/feed` creates or rotates a secret token; `DELETE` revokes it
    - `GET /calendar/feed.ics?token=…` serves events, bills and renewals with no session
- **App:**
  - a Calendar module with a month grid and a day agenda, an event sheet with repeat options,
    ICS import, and a feed URL dialog
  - the Today "On the calendar" panel lists today's items

## Capabilities

### New Capabilities
- `calendar`: events, recurrence, ICS import and feed, and money dates on the calendar.

## Non-goals

- CalDAV sync (later).
- Several calendars per household, invitations, reminders and notifications.
