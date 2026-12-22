# Design

## Transcript
The `assistant_messages` table stores one row per message. Each row has a `role` and a JSONB
`content`; the roles are:
- `user`: `{text}`
- `assistant`: `{text, tool_calls: [{id, name, input}], raw?: {provider, content}}`. `raw` is the
  provider's own content array. For Claude, it is the last attempt after any `fallback` block, with
  empty text blocks removed. It is replayed unchanged on the next turns, so thinking blocks are
  preserved and the history only grows by appending.
- `tool`: `{results: [{id, name, content, is_error}]}`

When `raw` is missing or comes from another provider, the provider rebuilds the message from
`text` and `tool_calls`.

## Prompts
The system prompt is constant: role, voice, safety rules and tool guidance. It never contains the
date. Each user message is sent with a short prefix such as `[2026-12-22 Tuesday, Europe/Zurich]`.
The prefix gives the model the date while the history stays append-only and the prompt cache stays
valid.

## Loop
For up to 8 iterations:
1. Call the provider with all messages and tools.
2. Store the assistant message.
3. If it has tool calls, run each one (unknown tool or invalid input → an error result), store the
   tool message, and continue.
4. Otherwise stop.

A refusal or a cut-off reply ends the turn with a short notice. Tool results are JSON, trimmed to
about 12 kB.

## Tool registry
`homy_core::assistant::tools()` returns each tool's name, description and JSON input schema.
`call(ctx, name, input)` runs a tool with the member's household and user ids. The tools reuse the
module services, so validation and scoping stay identical to the REST API. Write tools create or
update data; no tool deletes anything.

## MCP
JSON-RPC 2.0 over `POST /mcp`, protocol version `2025-06-18`.
- Requests are answered with `application/json`; notifications get `202`.
- `tools/call` returns `{content: [{type: "text", text}], isError}`.
- Authentication uses the regular `Auth` extractor, which accepts API tokens.
