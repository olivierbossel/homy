## 1. Server
- [x] 1.1 Migration `0091_contacts_external`: remote columns, `contact_remote_deletes`, dirty triggers, `account_id` → `connections`
- [x] 1.2 `contacts::dav::put_synced` / `delete_synced` inside a transaction (the write path phones use)
- [x] 1.3 CardDAV client (discovery, address books, ETag list, multiget, put/post, delete)
- [x] 1.4 Graph contacts: folders, list, create/update/delete, vCard mapping both ways
- [x] 1.5 Sync: push then pull per book, conflicts, status on book and connection; due loop every minute
- [x] 1.6 Connections: contacts service ready (Contacts app on), Google CardDAV scope, remote books list and add, unlink removes books, check syncs books
- [x] 1.7 Routes and `pnpm gen:api`

## 2. App
- [x] 2.1 Hooks and EN/FR strings
- [x] 2.2 Address book picker after connecting and from the connection's menu

## 3. Tests
- [x] 3.1 Unit tests: Graph mapping both ways
- [x] 3.2 Integration `tests/contacts_external.rs`: CardDAV both ways against Homy's own CardDAV, Google over CardDAV with a token, Microsoft Graph mock, conflicts, read-only, privacy, turning contacts off
- [x] 3.3 e2e: connect "Other server" with CardDAV, add a book, edit in Homy, the change reaches the server
