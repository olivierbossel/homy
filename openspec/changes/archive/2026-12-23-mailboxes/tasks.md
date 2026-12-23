## 1. Server
- [x] 1.1 Migration `0070_mailboxes`; `async-imap`, `mail-parser`, `tokio-rustls` dependencies
- [x] 1.2 `homy-core::mailboxes`: store, monitors and kinds per app, matching, privacy
- [x] 1.3 IMAP client (TLS, LOGIN, XOAUTH2, search, fetch) and the connection test with the host check
- [x] 1.4 Poll: first run and look back, UIDVALIDITY, dedupe, attachments to the inbox, errors and backoff
- [x] 1.5 OAuth: admin clients, start, callback, token refresh
- [x] 1.6 Routes, `mailbox.poll` job, scheduler; `pnpm gen:api`

## 2. App
- [x] 2.1 Core hooks (`packages/core/src/mailboxes.ts`) and EN/FR strings
- [x] 2.2 Settings → Email: list, add (OAuth, IMAP presets), monitors, messages
- [x] 2.3 Settings → Installation: OAuth clients

## 3. Tests
- [x] 3.1 Unit tests: matching, kinds, id_token parsing, authorize URLs
- [x] 3.2 Integration tests with a fake IMAP server: connect, wrong password, privacy, poll,
  dedupe, look back, app off, admin clients
- [x] 3.3 e2e `mailboxes.spec.ts` with a fake IMAP server next to the API
