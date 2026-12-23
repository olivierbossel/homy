## 1. Server
- [x] 1.1 Migration `0092_mail_outbox`
- [x] 1.2 IMAP: search by criteria, Drafts folder by special use, append
- [x] 1.3 SMTP sending (implicit TLS, STARTTLS, loopback plain; password or XOAUTH2); `Providers::smtp` saved at sign-in
- [x] 1.4 Mail tools `mail_search`, `mail_read` (attachments to the inbox), `mail_draft`, `mail_send`
- [x] 1.5 `assistant::tools_for`: tools per connection access, read-only cap; chat and MCP use it
- [x] 1.6 Outbox: list, send, cancel, expiry; routes and `pnpm gen:api`
- [x] 1.7 Channels: yes/no on the single pending message

## 2. App
- [x] 2.1 Hooks and EN/FR strings
- [x] 2.2 Pending messages in the assistant panel (Send, Cancel, context menu)

## 3. Tests
- [x] 3.1 Integration: access none offers no tools; read can't draft; draft lands in Drafts; send waits for confirmation, then reaches SMTP; expiry; another member gets 404; read-only member; MCP list
- [x] 3.2 Channels: yes sends, no cancels
- [x] 3.3 e2e: a pending message is sent from the assistant panel
