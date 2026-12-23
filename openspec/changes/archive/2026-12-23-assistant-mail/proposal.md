## Why
Members connect their mail accounts and choose, for each one, what the assistant may do with it
(none, read, draft, send). Today that choice is stored but does nothing: the assistant can't search
a member's mail, read a message, save an attachment to the inbox, or write a reply. Asking "did the
plumber answer?" or "reply to Anna that Saturday works" means leaving Homy.

## What Changes
- New assistant tools for the member's own connected mail, offered only for the accounts whose
  assistant access allows them:
  - `mail_search` and `mail_read` (access `read` or more): searched live over IMAP, nothing is
    stored; `mail_read` can save a message's PDFs and images to the member's inbox.
  - `mail_draft` (access `draft` or more): saves a draft in the account's Drafts folder.
  - `mail_send` (access `send`): prepares a message that leaves only once the member confirms it,
    in the app or by replying yes/no in their linked chat. An unconfirmed message expires after an
    hour.
- A read-only assistant (member policy) gets `mail_search` and `mail_read` at most. MCP clients see
  and call exactly the same tools.
- Messages are sent over SMTP with the account's password or its OAuth token (XOAUTH2); Google and
  Microsoft accounts get their SMTP server at sign-in.
- The assistant panel shows the messages waiting for confirmation, each with Send and Cancel.

## Capabilities
### New Capabilities
_None._

### Modified Capabilities
- `connections`: assistant access to mail now gives tools; messages waiting for confirmation.
- `assistant`: mail tools, and confirmation of messages before they leave.
- `channels`: yes/no answers confirm or cancel the one message waiting.

## Impact
- Migration `0092_mail_outbox` (`mail_outbox`).
- `homy-core`: `connections/mail_tools.rs`, `connections/outbox.rs`, IMAP search/list/append,
  SMTP sending; the assistant registry gains the mail tools; `ChannelCtx` carries the providers.
- API: `GET /connections/outbox`, `POST /connections/outbox/{id}/send`, `POST
  /connections/outbox/{id}/cancel`; `pnpm gen:api`.
- App: pending messages in the assistant panel, EN/FR strings.
