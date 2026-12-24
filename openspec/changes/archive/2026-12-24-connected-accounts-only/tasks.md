## 1. Server
- [x] 1.1 Remove the mailbox create, delete, check and sign-in routes and `mailboxes::{create,delete,check_now,oauth}`
- [x] 1.2 Remove `GET|PUT|DELETE /instance/mail-sign-in`; drop `sign_in` from `GET /mailboxes`
- [x] 1.3 Remove `POST /calendar/accounts/caldav` and `providers::connect_caldav`
- [x] 1.4 `pnpm gen:api`

## 2. Client
- [x] 2.1 Remove Settings → Email addresses; `email` links open Connected accounts
- [x] 2.2 `MailboxPanel` in each connection row with mail: status, pause, what to pick up, folder, picked-up messages; in the row's menu too
- [x] 2.3 Calendar "New calendar": On Homy, subscription, from a connected account (or a link to connect one)
- [x] 2.4 Calendar sheet: sign in again and manage the account in Connected accounts
- [x] 2.5 Remove the unused mailbox hooks and strings (EN and FR)

## 3. Tests
- [x] 3.1 Integration: addresses and CalDAV accounts are added as connected accounts; the old routes are gone
- [x] 3.2 e2e: picked-up messages and monitors in Connected accounts; calendars from a connected account; `/settings/email` opens Connected accounts
