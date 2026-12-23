## Apple profile
- `POST /api/calendar/devices/profile {name, server_url}` stores a one-use link and returns its
  path, `/api/calendar/profile/<token>.mobileconfig`. The stored row has the hashed token, the
  member, a device name, the server URL and an expiry 15 minutes ahead.
- `GET` on that path needs no session: Safari and System Settings download it without the app's
  bearer token.
  - It checks the link and that the member still has Calendar.
  - It creates the app password at that moment, so no secret is ever stored, and marks the link
    used.
  - It answers `application/x-apple-aspen-config`.
- The profile holds one `com.apple.caldav.account` payload: host, port and SSL come from the
  server URL the app uses, and the principal URL is `/dav/principal/`. The payload UUIDs are
  derived from the link, so a profile installed twice replaces the first.
- Unsigned: iOS shows "Not verified", which is acceptable for a self-hosted server.

## Android sync adapter
Kotlin, in `plugins/homy-calendar/android`, package `ch.homy.calendar`:
- `Ics`: pure Kotlin, unit tested. It parses VEVENTs (DTSTART/DTEND/DURATION with TZID, VALUE=DATE,
  RRULE, EXDATE, RECURRENCE-ID, VALARM) and writes them back.
- `Dav`: PROPFIND of the calendar home, `sync-collection` (when a token is gone, a full resync),
  `calendar-multiget`, PUT with `If-Match`/`If-None-Match: *`, and DELETE. Multistatus parsing is
  pure and unit tested.
- `CalendarSync` runs in this order:
  1. Calendars: one local calendar per remote collection. `_SYNC_ID` is its href and `CAL_SYNC1`
     its sync token. Its access level comes from `current-user-privilege-set`.
  2. Upload: dirty, deleted and new local events go up. Each object is written whole, as the series
     and its exceptions. `_SYNC_ID` is the object name, and `SYNC_DATA1` the ETag. A 412 drops the
     local change; the server wins.
  3. Download: the changes since the token, fetched with multiget. Each object becomes a series
     row plus exception rows (`ORIGINAL_SYNC_ID`, `ORIGINAL_INSTANCE_TIME`) and reminders
     (`METHOD_ALERT`).
- The account type is `ch.homy`. The authenticator only says "use the app".
  `ContentResolver.setSyncAutomatically` and a 1-hour periodic sync are set, and
  `supportsUploading` makes Android sync after local edits.
- Commands: `status`, `connect {serverUrl, username, password}` (asks for calendar permission
  first), `disconnect`, `sync`.

## App
- `CalendarDeviceAdapter` in `@homy/core`, with `kind: "android" | "apple" | "none"`, the same
  shape as the phone backup adapter:
  - on Android, it is the plugin;
  - in Tauri on iOS or macOS, or in a browser on an Apple platform, `apple` opens the profile
    link;
  - in tests, a fake.
- `useConnectCalendarDevice`:
  - Android: create an app password named after the device, then `connect`.
  - Apple: create a profile link, then open it.
- On sign out, the adapter's `disconnect` runs, the same way phone backup stops.
