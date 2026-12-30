# The MCP server follows the platform

## Why
Agents could use about 45 tools written by hand, while the API has 582 operations. Files had no tool; budgets,
subscriptions, accounts, chores and photos could only be read. Nothing noticed when a feature came without a tool, and what
agents were told about Homy named half of its apps. The protocol stopped at 2025-06-18. The approval page said an agent
"can't delete", though `delete_event` was offered to those that may change things.

## What Changes
- Agents search the API's own description (`find_operations`) and run what they find with `operation_read`,
  `operation_change` or `operation_delete`. A new route is there as soon as it exists.
- `mcp/catalog.rs` says which areas are open and which routes stay with the member. Its tests fail when a new area, or a
  route that may reach people or secrets or delete something, isn't decided on.
- Deleting is a permission of its own, off by default and for agents already connected.
- MCP 2026-07-28 beside the older versions; tools say whether they read, change or delete; web origins are checked.
- What agents are told about Homy follows the apps that are on and what they may do.

## Impact
- Specs: `agent-integration`, `assistant`.
- Server: `homy-api/src/mcp/`, migration 0204 (`oauth_grants.can_delete`). No change for the in-app assistant.
- App: a fourth switch on the approval page.
