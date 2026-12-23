## Why
Bank movements, bills and documents already reach members by email: PostFinance mails the account
document of each movement, and most companies send PDF bills. Today they have to be forwarded or
scanned by hand. Swiss banks don't open their APIs to self-hosted apps (bLink is for contracted
providers only), so a member's own mailbox is the way in. Other apps will reuse it.

## What Changes
- A member connects one or more email addresses: IMAP with a password (an app password for most
  providers), or "Sign in with Google / Microsoft" (OAuth, XOAUTH2) once the installation admin has
  entered the OAuth clients.
- For each address the member picks what to monitor (bills, documents; bank statements come with
  Money), with optional sender and subject filters, and how many past days to read the first time.
- Homy polls each address every 5 minutes in the background (Activity, pause), reads only new
  messages, and hands the attachments of matching messages to the Inbox (source `email`).
- Settings → Email lists the member's addresses, their status, last check, errors and the messages
  that were picked up. Only the member sees their addresses and messages; the owner doesn't.
- Admins set the Google and Microsoft OAuth clients in Settings → Installation.

## Non-goals
- Reading the body of a message without an attachment (HTML e-bills), sending mail, a forwarding
  address on Homy, STARTTLS on port 143, POP3.

## Impact
- Migration `0070_mailboxes` (`mailboxes`, `mailbox_messages`, `mailbox_oauth_pending`,
  `mail_oauth_clients`).
- `homy-core`: `mailboxes` (store, monitors, IMAP, OAuth, poll); `homy-api`: routes, OAuth callback,
  `mailbox.poll` job and scheduler.
- App: Settings → Email, admin OAuth clients; core hooks and EN/FR strings.
