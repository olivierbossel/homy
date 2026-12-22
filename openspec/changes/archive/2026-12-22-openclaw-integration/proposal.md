# Proposal

## Why

Families talk on Telegram and WhatsApp, not in a household app. OpenClaw runs an agent on those
channels. It should be able to ask Homy questions, add bills, events and shopping items, and file
the photos and PDFs a member sends, with a member's API token.

## What Changes

- **OpenClaw skill** in `integrations/openclaw/homy/`:
  - `SKILL.md` tells the agent when and how to use Homy. It is gated on `HOMY_URL` and
    `HOMY_TOKEN`, and `HOMY_TOKEN` is its primary env.
  - `scripts/homy.sh` is a dependency-light client: curl, plus jq when available. Commands:
    - `tools` lists the tools.
    - `call <tool> [json]` calls a tool over MCP.
    - `upload <file> [note]` sends a file to the inbox (source `agent`).
    - `status <id>` shows what the inbox made of a file.
- **Native MCP:** setup docs for agents that connect directly, OpenClaw's `mcp.servers` among them.
- **Setup guide:** creating a token, installing the skill, the Telegram/WhatsApp flow, and
  troubleshooting.
- **Server:**
  - Inbox items can be fetched by id with an API token. This already works.
  - `GET /mcp` answers 405, so streamable-HTTP clients fall back to plain POST. Done in
    `assistant`.

## Capabilities

### New Capabilities
- `agent-integration`: the OpenClaw skill and its client script.

## Non-goals

- A dedicated Telegram/WhatsApp bot inside Homy: OpenClaw owns the channels.
- Push notifications from Homy to chats (later).
