## 1. Server
- [x] 1.1 Migration `0051_caldav`: raw ICS, children, names, reminders, change log trigger, token scope
- [x] 1.2 ICS: raw VEVENT/VTIMEZONE capture, RECURRENCE-ID, VALARM, writing objects
- [x] 1.3 `calendar::dav`: list, get, put (If-Match/If-None-Match), delete objects; changes since a token
- [x] 1.4 Events: reminders, children in the range, Homy edits clear the raw ICS
- [x] 1.5 App passwords (`scope = dav`) and DAV authentication
- [x] 1.6 `routes/dav.rs`: OPTIONS, PROPFIND, REPORT, GET, PUT, DELETE, MKCALENDAR, PROPPATCH, well-known
- [x] 1.7 Reminder job to linked chats

## 2. App
- [x] 2.1 Hooks and EN/FR strings
- [x] 2.2 "Sync with your devices" dialog (CalDAV details, app passwords, feed link)
- [x] 2.3 Reminders in the event sheet and default reminders in calendar settings

## 3. Tests
- [x] 3.1 ICS unit tests (VALARM, RECURRENCE-ID, raw round trip)
- [x] 3.2 Integration tests: discovery, PROPFIND, PUT/GET/ETag, sync-collection, multiget, overrides, auth scope, Family privileges, reminders sent once
- [x] 3.3 e2e `calendar-sync.spec.ts`: create an app password, see the CalDAV details, a reminder in the event sheet
