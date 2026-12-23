## 1. Server
- [x] 1.1 Migration `0053_calendar_external`: accounts, remote columns, dirty trigger, tombstones, OAuth states
- [x] 1.2 CalDAV client (discovery, list, fetch, put, delete) and multistatus parsing
- [x] 1.3 ICS link fetching and splitting
- [x] 1.4 OAuth (PKCE, exchange, refresh); Google and Microsoft providers, Graph ⇄ ICS mapping
- [x] 1.5 Accounts service: connect, list, remote calendars, add, sync (push then pull), delete
- [x] 1.6 Routes, sync loop, read-only enforcement for CalDAV, assistant and API
- [x] 1.7 Integration tests: ICS, CalDAV both ways, permissions, Google (mock), Microsoft (mock)

## 2. App
- [x] 2.1 Core hooks and EN/FR strings
- [x] 2.2 New-calendar sources: ICS link, CalDAV, Google, Microsoft; remote calendar picker
- [x] 2.3 External section in calendar settings (account, sync, sign in again, disconnect)
- [x] 2.4 Read-only events and calendars
- [x] 2.5 e2e `calendar-external.spec.ts`

## 3. Docs
- [x] 3.1 Self-hosting: Calendar accounts, OAuth app setup, configuration reference
