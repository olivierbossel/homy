## Why
Each member can already talk to their own assistant from a private chat with the household's bot,
and spaces make sure it only sees their data and what is shared with them. But setting a channel up
is a job for a developer: WhatsApp needs a Meta Business account, an app, a webhook and three
secrets, and the Telegram and linking screens are short forms with no guidance. The goal is that
almost anyone can connect the household and link their own chat alone, by following the app.

## What Changes
- **WhatsApp with a spare phone**: a small bridge service (`integrations/whatsapp-bridge`, Go on
  whatsmeow) links a spare WhatsApp number to Homy as a linked device, like WhatsApp Web. The admin
  scans a QR code (or types a pairing code) and the household's WhatsApp is ready. One bridge serves
  every household of the installation. Meta's Business API stays as the advanced option.
- **WhatsApp keeps one channel**: members link "WhatsApp" whatever the connection; the household
  picks how its number is connected (`whatsapp_mode` = `bridge` or `cloud`). Digests, replies and
  inbox follow-ups go through whichever is in use.
- **Setup wizards** in Household → Channels: numbered steps with what you will see, a live check at
  each step (Telegram token checked with `getMe`, WhatsApp pairing state polled), "Something's
  wrong?" hints, and a last step that links the admin's own chat to test it end to end.
- **Linking for members** (You → Messaging): a QR code on computers and an "Open Telegram/WhatsApp"
  button on phones that opens the chat with the code already typed, a live "waiting… linked ✓", and
  a short note on privacy (your chat is yours; the assistant sees only your spaces).
- **Invites** remind the admin that the new member links their chat from You → Messaging, with a
  ready-to-send message.
- **Docs**: `docs/channels.md` rewritten as a beginner guide that mirrors the wizard, a French copy
  `docs/channels.fr.md`, the bridge in `docs/self-hosting.md` and `deploy/compose.yml` (profile
  `whatsapp`), and the OpenClaw README on per-member tokens.
- Migration 0102: `channel_settings.whatsapp_mode`, `whatsapp_number`.

## Impact
- Capability `channels` (modified). Server: `homy-core/src/channels/{mod,bridge}.rs`,
  `homy-api/src/routes/channels.rs`, config `HOMY_WA_BRIDGE_URL` / `HOMY_WA_BRIDGE_SECRET`.
  Client: `packages/core/src/hooks/channels.ts`, `apps/homy/src/routes/settings-channels.tsx`,
  the invite box in `settings-household.tsx`.
- New service: `integrations/whatsapp-bridge` (Dockerfile, compose profile). Unofficial: WhatsApp's
  terms do not allow it; the UI and docs say so and advise a spare number.
