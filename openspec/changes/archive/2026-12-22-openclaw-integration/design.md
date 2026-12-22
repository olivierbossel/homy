# Design

- **Auth:** the skill uses one member API token (`Authorization: Bearer`), created in Settings →
  Agents & API tokens. Everything the agent does is scoped to that member's household, and inbox
  items record the source `agent`.
- **A script rather than raw HTTP in the prompt:** a small script keeps the agent's commands short
  and the error handling in one place.
  - It speaks MCP JSON-RPC directly (`tools/call`). One tool registry serves the app, MCP and the
    skill.
  - It sends `X-Timezone`, taken from `HOMY_TZ` or the system, so "today" is right.
  - A tool error prints `Error: …` and exits 2; HTTP failures exit 1.
- **Media:** OpenClaw saves an incoming photo or document to a local file. The skill tells the
  agent to upload that path, then read `status` after a few seconds and confirm what was filed:
  the kind, the payee and amount, or that the item waits for review in the app.
- **Native MCP:** OpenClaw and other clients (Claude Desktop, mcporter) can register
  `<HOMY_URL>/mcp` as a streamable-HTTP server with the bearer header. The skill still owns file
  uploads, which MCP does not carry.
