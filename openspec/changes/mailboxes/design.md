## Storage
- `mailboxes`: household, member (`user_id`), provider (`imap` | `google` | `microsoft`), address,
  host, port, `tls` (on by default; off only to a server on this machine, like a mail bridge, which is
  also its default there), username, `secret` (sealed with the server key:
  the password, or the OAuth refresh token), folder (`INBOX`), monitors (JSONB list of
  `{kind, from, subject}`), `uid_validity`, `last_uid`, `lookback_days`, paused, `last_error`,
  `last_checked_at`, `next_check_at`. Unique on (household, member, lower(address)).
- `mailbox_messages`: what was picked up (only messages that matched a monitor): uid, Message-ID
  (unique per mailbox, so a message is never handled twice), date, sender, subject, monitor kind,
  status (`handled` | `ignored` | `failed`), the inbox items it made, error.
- `mailbox_oauth_pending`: the `state` of an OAuth sign-in in progress, with its PKCE verifier,
  member and provider; 15 minutes.
- `mail_oauth_clients`: per provider the client id, sealed client secret and (Microsoft) tenant.

## Monitors
A kind belongs to an app: `bills` → Invoices, `documents` → Documents (`bank_statements` → Money,
later). A kind is offered and run only while its app is on for the household and the member. A
message goes to the first monitor that matches, in the order bank statements, bills, documents.
`from` and `subject` are comma-separated words matched case-insensitively against the sender
(address and name) and subject; empty matches anything. Bills and documents send each PDF or image
attachment to `inbox::receive` with source `email` and a note "Email from …: subject"; a message
without one is recorded as `ignored`.

## Polling
`mailboxes::schedule` runs every minute: it claims due mailboxes
(`next_check_at <= now`, not paused, household jobs not paused) by moving `next_check_at` 5 minutes
ahead, and queues one `mailbox.poll` job each. "Check now" queues one directly. The job connects
(TLS via rustls with webpki roots, 30 s timeout), logs in (LOGIN or AUTHENTICATE XOAUTH2 with a
fresh access token), selects the folder and:
- first run: with `lookback_days > 0`, `UID SEARCH SINCE <date>`; otherwise only remembers
  `UIDNEXT - 1`;
- later: `UID SEARCH UID last+1:*`; a changed UIDVALIDITY starts over from the newest message.
At most 50 messages per run, oldest first; `last_uid` moves after each message. An error is stored
in `last_error` and the next check moves to 1 hour later; a good check clears it.

Hosts are resolved and refused when on a private network unless the installation allows private
networks (`storage_private_networks`), like storages.

## OAuth
- Start: `POST /mailboxes/oauth/{provider}` stores a pending state + PKCE verifier and returns the
  provider's authorize URL (Google: `https://mail.google.com/ openid email`, offline, consent;
  Microsoft: `https://outlook.office.com/IMAP.AccessAsUser.All offline_access openid email`).
- The redirect URI is `{HOMY_PUBLIC_URL or the request's origin}/api/mailboxes/oauth/callback`;
  Settings → Installation shows it to register with the provider.
- Callback (no session): checks the state, exchanges the code, reads the address from the id_token,
  creates or updates the member's mailbox (imap.gmail.com / outlook.office365.com:993), and answers
  a small page that says to go back to Homy. The app refreshes the list while the window is open.
- Each poll exchanges the refresh token for an access token; a rotated refresh token is saved.
- Known limits, written in the admin help: a Google client in "testing" mode loses its refresh
  tokens after 7 days; Microsoft needs the `IMAP.AccessAsUser.All` delegated permission.

## Client
Settings → Email: a list of addresses (status, last check, error, pause, check now, delete) and an
editor (monitors with filters). Adding: Google / Microsoft buttons when configured, else IMAP with
presets by domain (gmail.com, outlook.com/hotmail.com, icloud.com, infomaniak, proton bridge), a
hint about app passwords, and the connection test happens on save. Messages: the last 50 picked up,
with a link to the inbox item.
