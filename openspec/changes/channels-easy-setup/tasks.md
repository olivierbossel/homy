## 1. Bridge
- [x] 1.1 `integrations/whatsapp-bridge`: whatsmeow sessions per household, HTTP API, signed inbound, Dockerfile, README
- [x] 1.2 Compose profile `whatsapp` in `deploy/compose.yml`, `.env.example` entries

## 2. Server
- [x] 2.1 Migration 0102: `whatsapp_mode`, `whatsapp_number`
- [x] 2.2 `channels::bridge` client, config `HOMY_WA_BRIDGE_URL`/`HOMY_WA_BRIDGE_SECRET`, `channels::send_text`
- [x] 2.3 Routes: pair (POST/GET), bridge inbound (signed), status fields, remove logs out
- [x] 2.4 WhatsApp deep link in link codes; digests through `send_text`
- [x] 2.5 Integration tests: pairing, forged inbound rejected, a linked chat reaches the assistant as its member, digest through the bridge

## 3. App
- [x] 3.1 Hooks: pairing, status fields
- [x] 3.2 Telegram and WhatsApp wizards in Household → Channels (advanced Business API kept)
- [x] 3.3 Members: QR / open-app link, live linked state, privacy note
- [x] 3.4 Invite box: link-your-chat reminder and message to send
- [x] 3.5 Strings EN/FR

## 4. Docs and tests
- [x] 4.1 `docs/channels.md` beginner guide, `docs/channels.fr.md`, self-hosting, OpenClaw README
- [x] 4.2 e2e: Telegram wizard with the fake Bot API, WhatsApp wizard with a fake bridge, member QR linking
