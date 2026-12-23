## Why
The Calendar app has one flat list of events split only by space. Members want several calendars
(school, work, sport…), each either their own or the Family's, and want to choose per calendar
what an agent may do with it. Later changes (CalDAV, external calendars, invites) all need a
calendar as the unit of sync and sharing.

## What Changes
- A `calendars` table: name, color, owner (a member, or none for Family), source (`local` for
  now; `caldav`, `google`, `microsoft`, `ics` later) and agent access (`none`, `read`, `write`).
- Every event belongs to a calendar; its space follows the calendar. Existing events move to a
  default "Family" calendar or to their owner's default "Personal" calendar. UIDs are unique per
  calendar.
- Each member can hide calendars from their own view.
- Creating an event names a calendar; `space` still works and means that space's default calendar.
- Assistant, MCP and chat tools only see calendars with read or write access and only change
  events in calendars with write access. New tools: `calendars`, `update_event`, `delete_event`.
- App: calendar list with colors and show/hide, new-calendar dialog, calendar settings, calendar
  picker in the event sheet, context menus.

## Non-goals
CalDAV, external sources, device setup, invites, reminders and meeting links (later changes).

## Impact
- Migration `0050_calendars`.
- `homy-core`: `apps/calendar` (calendars, events, tools), member removal.
- `homy-api`: calendar routes.
- App: Calendar page, Today card, core hooks and strings.
