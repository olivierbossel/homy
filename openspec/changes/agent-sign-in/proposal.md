## Why
Agents such as Claude and ChatGPT can look into Homy's logs only when someone pastes them, and ChatGPT
can't connect at all: it accepts no fixed token, only signing in.

## What Changes
- Homy's MCP endpoint lets agents sign in with OAuth 2.1. The member sees who asks, picks the household
  and what the agent may do: look things up, add and change things, read logs.
- Four tools read logs: `logs_overview`, `logs_search`, `logs_trace` and `server_health`. Owners' agents
  read their household's logs, installation admins' agents can read them all.
- Settings → Agent & API tokens lists the connected agents and disconnects them. A new API token can be
  allowed to read logs.

## Non-goals
- New household actions for agents: they keep the assistant's tools and still can't delete.
- Client ID Metadata Documents: Claude and ChatGPT both still register themselves.

## Impact
- Specs: `agent-integration`, `logs`.
- Code: `homy-core` (`oauth_server`, `logs/tools`), `homy-api` (`routes/oauth`), migration 0171,
  `packages/core`, `apps/homy` (`/authorize`, token settings), `docs/debugging.md`.
