# WhatsApp bridge for Homy

Links a spare WhatsApp number to a Homy household as a linked device, the way WhatsApp Web does,
so members can chat with Homy on WhatsApp without a Meta Business account. Built on
[whatsmeow](https://github.com/tulir/whatsmeow). One bridge serves every household of an
installation; each household's device lives in its own SQLite file.

> Unofficial: WhatsApp's terms don't allow automated clients, and WhatsApp may block a number it
> suspects. Use a spare number, never a personal one. Meta's Business API (Homy → Household
> settings → Channels → WhatsApp → Business API) is the official alternative.

Setting it up for households: [docs/channels.md](../../docs/channels.md). Running it:
[docs/self-hosting.md#whatsapp](../../docs/self-hosting.md#whatsapp).

## Configuration

| Variable | Default | |
| --- | --- | --- |
| `HOMY_URL` | (required) | Where Homy listens, e.g. `http://homy:8787`. |
| `HOMY_WA_BRIDGE_SECRET` | (required, 16+ characters) | Shared with Homy. |
| `BRIDGE_ADDR` | `:8080` | Listen address. Keep it on the internal network. |
| `BRIDGE_DATA` | `data` (`/data` in the image) | One `<household>.db` per linked household. Holds device keys. |

Homy needs `HOMY_WA_BRIDGE_URL` (this service) and the same `HOMY_WA_BRIDGE_SECRET`.

## API

Every call carries `Authorization: Bearer <secret>`. Homy is the only client.

| Call | Does |
| --- | --- |
| `POST /sessions/{household}` `{"phone": "41791234567"}` | Start pairing. Without `phone`: a QR code (`qr`, rotates every ~20 s). With it: also a pairing `code` to type on the phone. Linked already: the current state. |
| `GET /sessions/{household}` | `{state, qr?, code?, number?, name?, error?}`, state `none`, `pairing`, `connecting`, `connected` or `logged_out`. |
| `DELETE /sessions/{household}` | Log the device out and delete its file. |
| `POST /sessions/{household}/send` `{"to": "41791234567", "text": "…"}` | Send a text. `to` is a number or a full JID. |
| `GET /health` | 204, no auth. |

Incoming one-to-one messages (not groups, status updates or the number's own messages) are posted
to `{HOMY_URL}/api/channels/whatsapp/{household}/bridge`:

```json
{"from": "41791234567", "name": "Ana", "text": "what's due?"}
{"from": "41791234567", "name": "Ana", "caption": "bill",
 "file": {"filename": "whatsapp.jpg", "mime": "image/jpeg", "data": "<base64>"}}
{"from": "41791234567", "name": "Ana",
 "file": {"filename": "voice.ogg", "mime": "audio/ogg; codecs=opus", "voice": true, "data": "<base64>"}}
```

with `X-Homy-Signature: sha256=<hex HMAC-SHA256 of the body, keyed with the secret>`. `from` is the
sender's number when WhatsApp gives it, or their full JID (`…@lid`) when it hides it. Images,
documents and voice messages up to 40 MB are forwarded. The bridge marks messages read and shows "typing…" while
Homy answers.

## Development

```sh
docker run --rm -v "$PWD":/src -w /src golang:1.26-bookworm go test ./...
docker build -t homy-whatsapp-bridge .
```
