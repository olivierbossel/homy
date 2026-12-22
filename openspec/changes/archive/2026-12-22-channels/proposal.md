# Proposal

## Why

Members should be able to talk to Homy from Telegram and WhatsApp without running another agent
platform. That means asking questions, adding things, and sending a photo of a bill to have it
filed. Homy already has the assistant, with its tools, and the inbox. What is missing is the
channels themselves.

## What Changes

- **Telegram**, built into the server:
  - An admin pastes a bot token from @BotFather in Settings → Channels.
  - The server long-polls the Bot API, so no public URL is needed.
  - The worker supervises one poller per household. It starts, stops and restarts the poller
    when the settings change.
- **WhatsApp:**
  - Uses Meta's official WhatsApp Business Cloud API.
  - An admin enters the phone number id, an access token and the app secret.
  - Homy shows the webhook URL and a verify token to paste into Meta's console.
  - Every incoming request is checked with `X-Hub-Signature-256`.
- **Linking people:**
  - A member creates a one-time code in the app. The code is valid for 15 minutes.
  - The member sends `/start <code>` to the Telegram bot (or opens the deep link), or
    `link <code>` on WhatsApp.
  - From then on, that chat acts as the member: the same household, the same permissions, and
    their own assistant conversation.
  - Members can see and remove their own links.
- **Messages:**
  - Text goes to the assistant and the answer comes back to the chat. `/new` starts a fresh
    conversation.
  - A photo or document goes to the inbox with the source `agent` and a note naming the channel
    and sender. The member then gets back what Homy read: the kind, title, payee, amount and due
    date, or that the file waits for review in the app.
  - Unknown chats are told how to link and nothing else; their messages are never processed.
- **App:** a Channels tab in Settings.
  - Admins: the bot token, status checks, and the WhatsApp fields with the webhook URL.
  - Every member: "Link my Telegram/WhatsApp" with the code, the deep link, and the list of
    linked chats.

## Capabilities

### New Capabilities
- `channels`: Telegram and WhatsApp access to the assistant and the inbox.

## Non-goals

- Unofficial WhatsApp Web bridges, which break WhatsApp's terms.
- Proactive messages such as reminders and morning summaries (a later change).
- Group chats: only direct messages are handled.
