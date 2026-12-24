## Context
Channels already route a linked chat to `channels::handle`, which runs the assistant as the linked
member (spaces decide what it sees). Telegram polls `getUpdates`; WhatsApp uses Meta's Cloud API
webhook. Digests send to every linked chat through `digests::deliver`.

## Decisions

### A bridge service, Homy as its client
`integrations/whatsapp-bridge` is a Go program on whatsmeow (the library behind most WhatsApp
bridges). It keeps one linked device per household, each in its own SQLite file under its data
dir, and exposes a small HTTP API protected by a shared secret (`Authorization: Bearer`):

| Call | Does |
| --- | --- |
| `POST /sessions/{household}` `{phone?}` | start pairing: QR code, or a pairing code for `phone` |
| `GET /sessions/{household}` | `{state, qr, code, number, name}`; state `none`, `pairing`, `connected`, `logged_out` |
| `DELETE /sessions/{household}` | log the device out and forget it |
| `POST /sessions/{household}/send` `{to, text}` | send a text message |

Incoming one-to-one messages (not groups, not status, not from the number itself) are posted to
`{HOMY_URL}/api/channels/whatsapp/{household}/bridge` with the text or the file (base64), signed
`X-Homy-Signature: sha256=<HMAC-SHA256(secret, body)>`. Homy answers 200 at once and handles the
message in the background, like the Cloud webhook. The bridge shows "typing…" while Homy works.
Senders are identified by phone number (digits, like the Cloud API); when WhatsApp only gives a
privacy id (LID) and the store cannot map it, the full JID is used and sending accepts it.

Alternatives: whatsapp-web.js (needs a headless Chrome, heavy), a Matrix bridge (needs a homeserver),
writing the protocol in Rust (no maintained library). whatsmeow is a single static binary.

### One WhatsApp channel, two connections
`channel_links.channel` stays `whatsapp`. `channel_settings.whatsapp_mode` says how the number is
connected: `cloud` (Meta, configured when the token is set) or `bridge` (configured when the bridge
reported the device connected and `whatsapp_number` is stored). One `channels::send_text` sends to a
link whatever the mode, used by replies, inbox follow-ups and digests. Switching modes keeps links
since both identify senders by phone number. Plan said a separate `whatsapp_web` kind; one kind is
simpler for members and keeps digests and specs unchanged.

### Pairing from the app
`POST /api/channels/whatsapp/pair` (admins) asks the bridge to start pairing and returns the session;
`GET /api/channels/whatsapp/pair` polls it, and when the bridge says `connected` it stores
`whatsapp_mode = bridge` and the number. The QR string is rendered by the app (`qrcode`); WhatsApp
rotates it about every 20 s, and the app polls every 2 s. Removing WhatsApp in bridge mode logs the
device out at the bridge. `GET /api/channels` reports `whatsapp.bridge_available` so the app only
offers the spare-phone path when the installation runs a bridge.

### Deep links for members
`LinkCode.url` is `https://t.me/<bot>?start=<code>` for Telegram and
`https://wa.me/<number>?text=link%20<code>` for WhatsApp when the number is known. On a computer the
app shows it as a QR code to scan with the phone; on a phone it is a button.

## Risks
- Unofficial: WhatsApp may ban a number used by a bridge. The wizard and docs say so, advise a spare
  number (a cheap prepaid SIM) and never the member's own, and keep the Business API as the
  official option.
- The bridge holds the device keys: it must stay on the internal network, its data dir is a secret.
