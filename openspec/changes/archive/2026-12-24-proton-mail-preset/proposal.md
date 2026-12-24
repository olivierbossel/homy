## Why
Members with Proton Mail can't connect it: Proton has no IMAP or SMTP of its own. Mail clients
reach it through Proton Mail Bridge, which runs on the member's machine and serves IMAP on
127.0.0.1:1143 and SMTP on 127.0.0.1:1025 with a password of its own and a self-signed
certificate (STARTTLS).

## What Changes
- A "Proton Mail" preset (mail only), with Bridge's local servers filled in and a link to
  Proton's Bridge setup page. The connect form asks for the "Bridge password".
- A plain connection, which Homy only allows to this machine, takes STARTTLS when the local
  server offers it, accepting the server's own certificate (the traffic never leaves the
  machine). This covers IMAP and SMTP.

## Impact
- Code: `connections/catalog.rs`, `connections/mod.rs`, `connections/mail.rs` (SMTP),
  `mailboxes/imap.rs`, the connect form, EN/FR strings.
- Limits: Bridge must run on the machine the Homy API runs on. A Bridge elsewhere needs TLS with
  a certificate Homy trusts.
