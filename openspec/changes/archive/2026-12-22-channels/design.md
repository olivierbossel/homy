# Design

## Data
`0014_channels.sql`:
- `channel_settings`, one row per household:
  - Telegram: token, bot username, update offset.
  - WhatsApp: phone number id, access token, app secret, verify token.
  - Secrets sit beside the AI key, in the same database. They are never returned by the API;
    only a `configured` flag is.
- `channel_links`: (channel, external chat id) → household, member, display name, and the current
  assistant conversation. Unique per (channel, external id).
- `channel_link_codes`: a SHA-256 hash of a 6-digit code, with household, member and expiry.
  Codes are single use.

## Telegram
- A supervisor task runs every 10 s. It reads the configured bots and keeps one poller per
  (household, token). It aborts pollers whose token changed or was removed.
- Each poller calls `getUpdates?timeout=25&offset=…`, handles updates one by one, and stores the
  offset after each update. A restart therefore never replays handled messages.
- Photos use the largest size; documents are taken as they are. Files go through `getFile` and the
  file URL, with a 20 MB Bot API limit.
- Replies use `parse_mode=HTML`. The assistant's `**bold**` becomes `<b>` and the rest is escaped.
  While working, the bot sends a `typing` chat action.
- The API base is configurable (`HOMY_TELEGRAM_API`) so tests can use a fake server.

## WhatsApp
- `GET /api/channels/whatsapp/{household}/webhook` answers the `hub.challenge` when
  `hub.verify_token` matches.
- `POST` on the same path:
  1. Verifies the HMAC-SHA256 of the raw body with the app secret.
  2. Answers 200 at once and handles the messages in a spawned task.
- Media go from the media id to the media URL, then to a download, all with the bearer token.
- Replies use `/{phone_number_id}/messages` and plain text.
- The Graph base is configurable (`HOMY_WHATSAPP_API`).

## Shared handler
`channels::handle(ctx, Incoming { channel, external_id, name, text | file })` returns the replies.
It is the same for both channels and is tested without any network.

## Waiting for the inbox
After an upload, the handler polls the item for up to 45 s, every 1.5 s, until it leaves
`processing`. If it is still processing then, the reply says Homy is still reading the file and
that it will be in the inbox.
