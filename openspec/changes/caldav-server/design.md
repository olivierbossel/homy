## Protocol surface
Paths don't name the user: an app password belongs to one member in one household.
- `/.well-known/caldav` → 308 `/dav/` (keeps the method, so PROPFIND follows)
- `/dav/` and `/dav/principal/`: the principal (current-user-principal, calendar-home-set,
  calendar-user-address-set `mailto:<email>`)
- `/dav/calendars/`: the calendar home; `/dav/calendars/<calendar id>/` a calendar;
  `/dav/calendars/<id>/<name>.ics` an object.
Properties: resourcetype, displayname, getctag, sync-token, getetag, getcontenttype,
supported-calendar-component-set (VEVENT), calendar-color, current-user-privilege-set,
supported-report-set, owner. Unknown properties answer 404 in their own propstat. XML is parsed
with `quick-xml` (namespace aware) and written by hand.

When the Calendar app is off, every DAV path answers 404, like the app's routes.

## Storage
- `events.ics`: the VEVENT as the client sent it (unfolded lines). It is served back verbatim,
  so properties Homy doesn't model survive. Any edit from Homy clears it, and the VEVENT is then
  generated from the columns. `events.ics_tz` keeps the VTIMEZONEs sent with it.
- A changed occurrence is a child row (`parent_id`, `recurrence_id`, the same UID and name). The
  range leaves those instances out of the series and shows the child instead. Deleting a child
  in Homy skips that occurrence; moving the series in time drops its children.
- `events.dav_name`: the object's resource name (client-chosen, or `<id>.ics`), unique per
  calendar among series.
- `calendar_changes(seq, calendar_id, dav_name)` is filled by a trigger on `events`, so every
  path (app, assistant, import, DAV) is tracked. Sync token = `…/sync/<seq>`. ETag of an object =
  the last seq for its name. CTag = the last seq of the calendar.
- App passwords live in `api_tokens` with `scope = 'dav'` and the prefix `hdav_`. They never
  authenticate `/api` (`authenticate` only accepts `hk_` API tokens), and API tokens never
  authenticate DAV.

## Permissions
The same as the app: Family calendars are visible to every member; changing a Family calendar's
name or color through PROPPATCH needs the owner or an admin; MKCALENDAR creates a calendar in
the member's own space.

## Reminders
`events.reminders INT[]` (minutes before the start, at most 5, up to 4 weeks) and
`calendars.default_reminders`, used when a new event doesn't give its own. Parsed from and
written as `VALARM` with `ACTION:DISPLAY` and a relative `TRIGGER`. A job runs every minute: an
occurrence whose reminder time fell in the last 10 minutes is claimed in
`calendar_reminders_sent` (so concurrent servers send it once) and sent to the chats of the
event's owner, or, for a Family event, of the member who created it.
