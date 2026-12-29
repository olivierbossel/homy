# Chat with Homy from Telegram or WhatsApp

*Version française : [channels.fr.md](channels.fr.md).*

Each member of the household can have a private chat with Homy in Telegram or WhatsApp. They
write to it the way they use the Ask bar in the app:

- "What do we still have to pay this month?"
- "Add milk, eggs and 2 kg of apples to the shopping list."
- "Put Tom's dentist on 12 January at 2:30 pm."
- A **photo or PDF** of a bill or letter goes to their inbox. Homy reads it and answers with what
  it found, for example "Bill: Swisscom, CHF 84.50, due 31.12.2026". It waits there until they
  accept it, unless they let Homy accept what it is sure of (**Inbox → Options → Accept
  automatically**).

**Your chat is private.** The household shares one Telegram bot and one WhatsApp number, but
each member links their own chat. Other members can't read it, and the assistant there acts as
you: it sees your own things and what is shared with you (Family and the spaces you are part of),
nothing else. Your partner's private bills or a gift list kept from you stay hidden, in the chat
as in the app.

There are two parts:

1. **Once per household**, the owner or an admin connects Telegram, WhatsApp or both:
   [Telegram](#connect-telegram-5-minutes), [WhatsApp](#connect-whatsapp-10-minutes).
2. **Each member** links their own chat in a minute: [link your chat](#link-your-chat).

Homy shows the same steps on screen, so you can follow them there instead.

---

## Connect Telegram (5 minutes)

Telegram is the simplest option. It works from any home server, without a public address.

You need Telegram on your phone or computer, and an admin account in Homy.

1. **Create a bot.** In Homy, open **Household settings → Channels**. Under Telegram, tap
   **Open @BotFather**. (You can also search for `@BotFather` in Telegram; it has a blue check
   mark.) Tap **Start**, then send `/newbot`.
2. **Name it.** BotFather asks for two things:
   - a name people will see, for example `Homy Dupont`;
   - a username that ends in `bot`, for example `homy_dupont_bot`. If it is taken, try another.
3. **Paste the token.** BotFather answers with a long token such as
   `123456789:AAHk3…`. Copy all of it, paste it in Homy under **Bot token** and tap **Connect**.
   Homy checks it with Telegram and shows **Connected as @homy_dupont_bot**.
4. **Test it.** Tap **Link my Telegram** and follow [link your chat](#link-your-chat). Then send
   the bot "hello".

**Something's wrong?**

| You see | Do this |
| --- | --- |
| "This doesn't look like a bot token" | Copy the whole token: the numbers, the colon and the letters, without spaces. |
| The token is refused | It was mistyped or revoked. Send `/token` to BotFather, pick your bot and copy the new one. |
| "Already connected to another household" | Each household needs its own bot. Create another one with `/newbot`. |
| The bot doesn't answer | Wait 10 seconds after connecting, then try again. Check that Homy's server is on. |

## Connect WhatsApp (10 minutes)

There are two ways. Homy offers the one your server supports.

### With a spare phone (easy)

Homy links to a WhatsApp number the way WhatsApp Web does. Members then message that number.

> **Use a spare number, never your own.** This connection is not official: WhatsApp may block a
> number it suspects of automation. A prepaid SIM in an old phone is enough. Use an official
> WhatsApp Business number if you need certainty (see below).

You need:
- a phone with WhatsApp (or WhatsApp Business) on the spare number. It has to stay on and
  online now and then; it doesn't need to be with you;
- an admin account in Homy;
- the WhatsApp bridge running on your server. If Homy says "needs the WhatsApp bridge", ask
  whoever runs your server ([self-hosting guide → WhatsApp](self-hosting.md#whatsapp)).

Steps:
1. **Get a spare number.** Put the SIM in the spare phone, install WhatsApp and set it up with
   that number. Give it a name and picture people will recognise, for example "Homy".
2. **Link it to Homy.** In Homy, open **Household settings → Channels → WhatsApp → With a spare
   phone**, and tap **Show the QR code**. On the spare phone, open WhatsApp → **Settings**
   (on iPhone) or **⋮** (on Android) → **Linked devices** → **Link a device**, and scan the
   code on screen. Homy shows **Connected · +41 …** a few seconds later.
   - Can't scan? Tap **Link with a phone number instead**, type the spare number with its
     country code, and tap **Get a code**. On the phone, choose **Link with phone number
     instead** and type the 8-character code.
3. **Test it.** Tap **Link my WhatsApp** and follow [link your chat](#link-your-chat).

**Something's wrong?**

| You see | Do this |
| --- | --- |
| The QR code doesn't scan | It changes every 20 seconds: scan the newest one. Make the window bigger or zoom in. |
| Nothing happens after scanning | Keep the spare phone online with WhatsApp open for a minute. |
| "Can't link new devices at this time" | Update WhatsApp. A number set up very recently may have to wait a few hours. |
| "The spare phone isn't connected" in Homy | Turn the phone on and connect it to the internet. If it was unlinked in WhatsApp, tap **Disconnect** in Homy and link it again. |

### With the WhatsApp Business API (official)

Meta's official API. It needs more set-up: a Meta developer account, and Homy reachable from the
internet over **HTTPS** (a reverse proxy such as Caddy, or a tunnel such as Cloudflare Tunnel or
Tailscale Funnel).

1. In Meta's developer dashboard, create an app with the WhatsApp product and add a phone
   number (Meta's test number works to try it out). Note:
   - the **Phone number ID** (WhatsApp → API setup);
   - a permanent **access token**, from a system user with `whatsapp_business_messaging`;
   - the **App secret** (App settings → Basic).
2. In Homy, open **Household settings → Channels → WhatsApp → Business API**, enter the three
   values and tap **Connect**. Homy shows a **callback URL** and a **verify token**.
3. In Meta, open WhatsApp → Configuration, enter that callback URL and verify token, and
   subscribe to the **messages** field.
4. Link your own chat to test it.

Homy checks every message Meta sends against the app secret.

---

## Link your chat

Every member does this once, from their own Homy account.

1. In Homy, open **Settings → Messaging** and tap **Link my Telegram** or **Link my WhatsApp**.
   A 6-digit code appears. It works once, for 15 minutes.
2. Open the chat with the code already typed in:
   - **on your phone**, tap **Open in Telegram** or **Open in WhatsApp**;
   - **on a computer**, scan the QR code next to the code with your phone's camera.
3. Send the message (`/start 123456` in Telegram, `link 123456` in WhatsApp). You can also type
   it yourself to the household's bot or number.
4. Homy answers "Done: this chat is linked", and the app shows your chat. Try "What's due this
   week?" or send a photo of a bill.

If Homy says chat is turned off for you, the household owner can turn it on in **Household
settings → Members**. Tap **Unlink** in Settings → Messaging to unlink a chat, for example a lost
phone.

### What you can send

- Any question or request, in English or French.
- `/new` starts a fresh conversation.
- Voice messages (five minutes at most): Homy writes down what you say, repeats it and answers. To
  send an email it prepared, write “yes”: a spoken one is not enough.
- Photos and PDFs (up to 20 MB on Telegram): they go to your inbox. Add a caption to leave a
  note. On Telegram, several photos of a letter sent together can become one scanned PDF.
- When the assistant prepares an email for you, answer `yes` to send it or `no` to cancel.

Only private chats are answered; group chats are ignored.

### Invite someone and get them chatting

When an admin creates an invite (**Household settings → Members → Invite someone**), Homy shows a message
to send with it: where to join, the code, and how to link their chat afterwards.

---

## Privacy and security

- Each chat acts as its member only. Other members, and the admins, can't read your chat. The
  assistant can't see other members' private things.
- A linked chat can do what you can do in the app, except delete things. Unlink a lost phone in
  Settings → Messaging. Disconnecting the bot or the number stops every chat of the household.
- Bot tokens, WhatsApp keys and the spare phone's link are stored on your Homy server and never
  shown in the app.
- Messages pass through Telegram's or WhatsApp's servers, then go to the AI provider set in
  Settings → AI. Choose Ollama if everything must stay at home.

## Other agents

Homy also exposes its tools over MCP (`/mcp`). `integrations/openclaw` has a skill for people
who already run an OpenClaw agent: give each person their own token, and their agent sees only
their spaces. It is optional; the channels above need nothing else.

## For operators

- `HOMY_WA_BRIDGE_URL` and `HOMY_WA_BRIDGE_SECRET` turn on the spare-phone option: see
  [self-hosting → WhatsApp](self-hosting.md#whatsapp) and
  [`integrations/whatsapp-bridge`](../integrations/whatsapp-bridge/README.md).
- `HOMY_TELEGRAM_API` (default `https://api.telegram.org`) points to another Bot API server,
  for example a local `telegram-bot-api` server, which allows files larger than 20 MB.
- `HOMY_WHATSAPP_API` (default `https://graph.facebook.com/v21.0`) sets the Graph API version.
