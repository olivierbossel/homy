## 1. Server
- [x] 1.1 Migration `0090_connections`: `connections`, `connection_oauth_states`, `connection_providers`, `oauth_providers` (renamed), `connection_id` on `mailboxes` and `calendar_accounts`
- [x] 1.2 `homy-core::connections`: catalog, credentials, list/get/update/delete, privacy
- [x] 1.3 OAuth (shared with calendars), per-resource tokens with locked refresh, reauth
- [x] 1.4 Service checks and linking: mailbox and calendar account per connection; app-password and other-server connect; Nextcloud login flow
- [x] 1.5 Mailboxes and calendar sync read credentials from the connection; legacy endpoints become wrappers
- [x] 1.6 Adopt existing mailboxes and calendar accounts at startup
- [x] 1.7 Admin: providers on/off and OAuth clients; routes; `pnpm gen:api`

## 2. App
- [x] 2.1 Core hooks `packages/core/src/hooks/connections.ts` and EN/FR strings
- [x] 2.2 Settings → Connected accounts: list, context menu, connect dialog, services and assistant access
- [x] 2.3 Email and Calendar point to Connected accounts; admin panel Connected services

## 3. Tests
- [x] 3.1 Unit tests: catalog, scopes per service, credentials
- [x] 3.2 Integration tests `tests/connections.rs`: preset connect, OAuth one sign-in, reauth, privacy, guest, provider off, services on/off, adoption
- [x] 3.3 Existing mailbox and calendar tests still pass
- [x] 3.4 e2e `connections.spec.ts`
