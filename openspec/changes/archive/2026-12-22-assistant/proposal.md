# Proposal

## Why

Homy holds the household's bills, money, calendar, contacts and shopping. Members should be able to
ask for things in plain language ("what do we still have to pay this month?", "add milk and eggs",
"when is the dentist?") from the app's Ask bar, and external agents such as OpenClaw on Telegram or
WhatsApp should reach the same abilities with an API token.

## What Changes

- **Provider chat with tools:** `homy-ai` gains a chat call with tools.
  - Claude uses the Messages API with client tools, adaptive thinking and server-side fallbacks.
    Assistant turns are stored as returned and replayed unchanged.
  - Ollama uses `/api/chat` with `tools`.
- **One tool registry, scoped to the household**, used by both the chat and MCP:
  - overview of what needs attention
  - bills: list, add, mark as paid
  - subscriptions
  - budget for a month
  - transactions search
  - documents search
  - calendar: range, add an event
  - contacts: search, details with activity
  - shopping: lists and items, add items
- **Conversations:**
  - `POST /assistant/messages` sends a message, runs the tool loop (at most 8 model turns) and
    returns the new messages. Every tool call is shown with its result.
  - Conversations are listed, read and deleted per member.
- **MCP:** `POST /mcp` serves the Model Context Protocol (streamable HTTP, JSON responses).
  - It implements `initialize`, `tools/list`, `tools/call` and `ping`.
  - It accepts a member's API token or session.
- **App:**
  - The Ask bar and ⌘K palette open an assistant panel with the conversation, tool chips that link
    to the module concerned, and suggestions.
  - Settings → API tokens explains how to connect an agent with the MCP URL.

## Capabilities

### New Capabilities
- `assistant`: chat with tools over household data, conversations, and the MCP endpoint.

## Non-goals

- Voice input and streaming responses (later).
- Tools that delete data.
