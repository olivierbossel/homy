## Context
Connections (change `connected-accounts`) hold a member's mail account with its IMAP (and SMTP)
server and credentials, plus `mail_agent_access`. The assistant's tools are a static list per
member (`assistant::tools(apps, can_write)`), used by the in-app chat, the chat channels and the
MCP endpoint.

## Goals / Non-Goals
- Goals: search, read, draft and send from the assistant, within each account's access; nothing
  leaves without the member's say-so; no mail is copied into Homy.
- Non-Goals: a mail client in the app, folders other than the inbox for search, HTML composition,
  attachments on outgoing mail.

## Decisions
- **Tools depend on the member's connections.** `assistant::tools_for(ctx)` adds the mail tools to
  the static list from the member's connections with mail: the highest access across them picks
  the tools, and each call checks the access of the account it uses. Read-only members are capped
  at `read`. `assistant::send` and the MCP `tools/list`/`tools/call` all use `tools_for`.
- **Account choice.** Each tool takes an optional `account` (the address). Without it, the first
  account allowing the action is used. A message id is `<connection id>:<uid>` in the inbox, so
  `mail_read` and replies find their account.
- **Live IMAP.** `mail_search` runs `UID SEARCH` (TEXT, FROM, SUBJECT, SINCE, UNSEEN) on INBOX and
  fetches the newest matches (10 by default, 20 at most) with `BODY.PEEK[]`, so nothing is marked
  read. Each result carries the sender, subject, date, a 200-character snippet and attachment names.
  `mail_read` returns the plain text (cut at 20 000 characters).
- **Drafts.** `mail_draft` builds the message with lettre (In-Reply-To and References when it
  answers a message) and APPENDs it with `\Draft` to the folder with the `\Drafts` special use, or
  `Drafts` if none.
- **Sending needs the member.** `mail_send` stores the message in `mail_outbox` (pending, expires
  after 1 hour) and returns its id with an instruction to ask the member to confirm. The app lists
  pending messages; Send delivers it over SMTP (port 465 implicit TLS, otherwise STARTTLS, plain
  only to a loopback host; XOAUTH2 with the account's mail token or the password) and marks it
  sent; Cancel marks it cancelled. A channel message "yes/oui/send/envoie" or "no/non/cancel/annule"
  acts on the member's single pending message; with none or several, it goes to the assistant.
  Nothing in the assistant itself can confirm.
- **SMTP of OAuth accounts.** `Providers::smtp(provider)` (`HOMY_GOOGLE_SMTP`,
  `HOMY_MICROSOFT_SMTP`, default `smtp.gmail.com:465` and `smtp.office365.com:587`) is saved at
  sign-in and used as a fallback for accounts signed in before.

## Risks / Trade-offs
- A prompt-injected email could ask the assistant to send mail: sending always waits for the
  member, who sees the recipients and text first.
- Live IMAP is slower than a local index; searches are bounded (20 messages, 60 s timeout).
