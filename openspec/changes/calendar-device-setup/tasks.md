## 1. Server
- [x] 1.1 Migration `0052_calendar_profiles`
- [x] 1.2 Profile link (create) and one-use download that makes the app password
- [x] 1.3 Integration tests: profile content, single use, expiry, Calendar off

## 2. Android plugin
- [x] 2.1 Plugin scaffold (`homy-calendar`), registration, permissions, account and sync services
- [x] 2.2 ICS and multistatus parsing (unit tests)
- [x] 2.3 Sync: calendars, upload, download, reminders, exceptions
- [x] 2.4 Commands: status, connect, disconnect, sync

## 3. App
- [x] 3.1 Device adapter (Android plugin, Apple profile, none) and core hooks, EN/FR strings
- [x] 3.2 "This device" in the Sync dialog, one-time offer on the Calendar page, remove on sign out
- [x] 3.3 e2e `calendar-device.spec.ts` (Apple profile download, fake Android connect and sign out)
