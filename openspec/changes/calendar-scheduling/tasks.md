## 1. Server
- [x] 1.1 Migration `0054_calendar_scheduling`: guests, organizer, meeting link, sequence, Zoom provider
- [x] 1.2 ICS: read and write ORGANIZER, ATTENDEE (PARTSTAT), CONFERENCE/URL; iMIP REQUEST/CANCEL
- [x] 1.3 `mail.rs` (SMTP config, multipart with text/calendar)
- [x] 1.4 Guests service: set guests, answers, invitations list; touch event on change
- [x] 1.5 Invite job: REQUEST / CANCEL by sequence; answer page and POST
- [x] 1.6 Meetings: settings, Jitsi, Google Meet, Teams, Zoom (OAuth account)
- [x] 1.7 CalDAV and sync keep guests; Graph attendees for Microsoft
- [x] 1.8 Assistant `invite` and `meeting`
- [x] 1.9 Integration tests: guests and visibility, emails (fake SMTP), answers, meetings (mocks), CalDAV round trip

## 2. App
- [x] 2.1 Core hooks and EN/FR strings
- [x] 2.2 Event editor: guests, answers, meeting link, Join
- [x] 2.3 Invitations panel and answering
- [x] 2.4 Calendar settings: meeting providers; Zoom connection
- [x] 2.5 e2e `calendar-scheduling.spec.ts`

## 3. Docs
- [x] 3.1 Self-hosting: SMTP, Zoom, new Google/Microsoft scopes
