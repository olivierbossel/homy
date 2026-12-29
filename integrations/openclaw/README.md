# Homy for OpenClaw (Telegram, WhatsApp, …)

> Homy has **built-in** Telegram and WhatsApp channels (see `docs/channels.md`): you don't need
> OpenClaw for that. This skill is for people who already run an OpenClaw agent and want it to
> reach Homy too.

This folder lets an [OpenClaw](https://docs.openclaw.ai) agent use your Homy. Family members can
then talk to Homy from the chat apps they already use:

- "What do we still have to pay this month?"
- "Add milk and eggs to the shopping list."
- "Put the dentist on 12 January at 14:30 for Tom."
- *sends a photo of a bill* → it lands in Homy's inbox, is read, and waits for you to accept it (or is accepted at once, above the confidence you chose).

## 1. Create a token in Homy

Open Homy → **Settings → Agents & API tokens**, name a token (for example "OpenClaw · Telegram")
and copy it. It acts as you, inside your household only. You can revoke it there at any time.

## 2. Install the skill

Copy the `homy` folder to one of OpenClaw's skill folders:

```bash
cp -R integrations/openclaw/homy ~/.openclaw/skills/homy        # every agent on this machine
# or: cp -R integrations/openclaw/homy <workspace>/skills/homy  # one agent only
```

Then give it your server address and token in `~/.openclaw/openclaw.json`:

```json5
{
  skills: {
    entries: {
      homy: {
        enabled: true,
        apiKey: "hk_…your token…",            // becomes HOMY_TOKEN
        env: {
          HOMY_URL: "https://homy.example.org",
          HOMY_TZ: "Europe/Zurich",            // optional, defaults to the machine's zone
        },
      },
    },
  },
}
```

The skill needs `curl` and either `jq` or `python3`. OpenClaw only offers it to the agent when
these and the two variables are present. If your agent runs in a Docker sandbox, also pass
`HOMY_URL` and `HOMY_TOKEN` through `agents.defaults.sandbox.docker.env`.

## 3. Connect your chats

Set up the Telegram or WhatsApp channel in OpenClaw as its documentation describes. Nothing in
Homy changes per channel. When someone sends a photo or PDF, OpenClaw saves it, and the skill
tells the agent to upload it with `homy.sh upload` and report what Homy understood.

Give each person their own token, from their own Homy account, and their own agent or channel
binding. A token acts as its member: the agent sees that person's own things and what is shared
with them (Family and their shared spaces), nothing else, and Homy records who added what. A
shared token sees only what its member sees, so avoid one "family" token for everyone: private
items of the others stay out of reach.

Homy also has its own Telegram and WhatsApp channels, with a private chat per member and nothing
to install: see [docs/channels.md](../../docs/channels.md). OpenClaw is for people who already run
it.

## Native MCP (optional)

Homy also serves its tools over the Model Context Protocol at `<HOMY_URL>/mcp`: streamable HTTP
with JSON responses, and the token as a bearer header. MCP clients can connect directly:

- OpenClaw (`mcp.servers`, or `nodeHost.mcp.servers` on a node):
  `{ url: "https://homy.example.org/mcp", transport: "streamable-http", headers: { Authorization: "Bearer hk_…" } }`
- Claude Desktop, mcporter and other clients: the same URL and header.

MCP covers questions and changes. Uploading files still goes through `homy.sh upload` or
`POST /api/inbox`.

## Using the script by hand

```bash
export HOMY_URL=https://homy.example.org HOMY_TOKEN=hk_…
integrations/openclaw/homy/scripts/homy.sh tools
integrations/openclaw/homy/scripts/homy.sh call overview
integrations/openclaw/homy/scripts/homy.sh upload ~/Downloads/facture.pdf "from my phone"
```

## Troubleshooting

| Message | Fix |
| --- | --- |
| `the token was refused` | The token was revoked or mistyped: create a new one. |
| `cannot reach …` | Check `HOMY_URL`, and that the agent's machine can reach the server. |
| `AI is not set up yet` | An admin adds an Anthropic API key or an Ollama server in Settings → AI. Uploads still land in the inbox for manual review. |
| Dates are off by a day | Set `HOMY_TZ` to your time zone. |

`./test.sh` checks the script against a running server (`HOMY_URL` and `HOMY_TOKEN` must be set).
