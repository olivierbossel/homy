# Talking to Homy from Telegram and WhatsApp

Homy has its own chat agent. Family members can write to it in Telegram or WhatsApp just as they
would in the app's Ask bar:

- "Qu'est-ce qu'on doit encore payer ce mois-ci ?"
- "Add milk, eggs and 2 kg of apples to the shopping list."
- "Mets le dentiste de Tom le 12 janvier à 14h30."
- They can also send a **photo or PDF** of a bill or letter. It lands in the inbox, Homy reads
  it, and the chat gets back what it found, for example "Bill: Swisscom, CHF 84.50, due
  31.12.2026".

The agent is Homy's assistant: same tools, same AI provider (Settings → AI). It acts as the
member who linked the chat, inside that member's household. Nothing else has to be installed.

## Telegram (recommended, 2 minutes)

Telegram works from any home server. Homy fetches the messages itself, so no public address or
port forwarding is needed.

1. In Telegram, open **@BotFather**, send `/newbot` and choose a name such as "Homy Dupont".
   Copy the token it gives you.
2. In Homy, an admin opens **Settings → Channels → Telegram**, pastes the token and clicks
   **Connect**.
3. Each member taps **Link my Telegram**. They either open the link it shows, or send
   `/start 123456` to the bot. The code works once and expires after 15 minutes.

Chat commands:
- `/new` starts a fresh conversation.
- Any other text is a question or a request.
- Photos and documents (up to 20 MB) go to the inbox. Add a caption to leave a note.

Only private chats are answered; the bot ignores groups. A chat that is not linked only gets
instructions on how to link it.

## WhatsApp

WhatsApp uses Meta's official **WhatsApp Business Cloud API**. Unofficial WhatsApp Web bridges
break WhatsApp's terms and get numbers banned, so Homy does not use them. You need:

- A Meta developer app with the WhatsApp product, and a business phone number. Meta's test
  number works for trying it out.
- Homy reachable from the internet over **HTTPS**, because Meta calls Homy's webhook. A reverse
  proxy such as Caddy or Traefik, or a tunnel such as Cloudflare Tunnel or Tailscale Funnel,
  does the job.

Setup:
1. In Meta's dashboard, collect three values:
   - the **Phone number ID** (WhatsApp → API setup)
   - a permanent **access token**, from a system user with `whatsapp_business_messaging`
   - the **App secret** (App settings → Basic)
2. In Homy, an admin opens **Settings → Channels → WhatsApp**, enters the three values and
   clicks **Connect**. Homy then shows a **callback URL** and a **verify token**.
3. In Meta, open WhatsApp → Configuration, enter that callback URL and verify token, and
   subscribe to the **messages** field.
4. Each member taps **Link my WhatsApp** and sends `link 123456` to the number.

Every incoming request is checked against the app secret (`X-Hub-Signature-256`).

## Privacy and security

- Bot tokens and WhatsApp credentials are stored in your Homy database, like the AI key. They
  are never sent back to the app.
- A linked chat can do what its member can do in the app, except delete things. Unlink a lost
  phone in Settings → Channels. Disconnecting the bot stops all chats at once.
- Messages pass through Telegram's or Meta's servers. They then go to the AI provider you
  configured. Choose Ollama if everything must stay at home.

## Other agents

Homy also exposes its tools over MCP (`/mcp`). `integrations/openclaw` has a skill for people
who already run an OpenClaw agent. It is optional: the built-in channels above do the same
without it.

## Configuration for operators

- `HOMY_TELEGRAM_API` (default `https://api.telegram.org`) points to another Bot API server,
  for example a local `telegram-bot-api` server, which allows files larger than 20 MB.
- `HOMY_WHATSAPP_API` (default `https://graph.facebook.com/v21.0`) sets the Graph API version.
