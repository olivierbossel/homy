## Context

Membership lives in `household_members (household_id, user_id, role)`. `AuthContext` already
carries the household's `AppSet`; the route gate, assistant, MCP and calendar links read it.

## Decisions

### Policy columns on `household_members`
`profile`, `disabled_apps`, `storage_quota_bytes`, `ai_enabled`, `ai_monthly_messages`,
`ai_monthly_scans`, `channels_allowed`, `assistant_can_write`. NULL limits mean "household
default" (storage) or "unlimited" (AI). One row per membership keeps the policy scoped to the
household, and the existing join in `authenticate` loads it for free.

### Effective apps in `AuthContext.apps`
`ctx.apps` becomes `household apps − member's disabled apps`. Every existing consumer (route gate,
tools, calendar soft links, contacts activity) then applies per member with no further change.
Settings → Apps keeps showing the household set (from the household record).

### Child profile
Switching a member to child applies defaults once (money apps off, assistant read-only, 200
messages and 50 scans a month, 2 GB quota); the owner can still change each control. Owners and
admins supervise children (used by personal spaces). The owner's own policy cannot be restricted.

### AI metering
`homy-ai` returns `Usage { input_tokens, output_tokens }` with `chat` and `extract` (Claude reports
it in the response, Ollama as `prompt_eval_count`/`eval_count`). `ai_usage` aggregates per
household, member, month and kind (`chat`, `scan`, `categorize`). Household-level work
(categorization) is recorded under the nil UUID. The message limit counts member messages (one per
`send`, whatever the number of tool turns); the scan limit counts inbox items and documents read
with AI for the member who uploaded them. Over the limit: chat returns 409 with a clear message;
scans skip AI and go to review with a note.

### Assistant rights
Each app's `tools.rs` lists its write tools in `WRITES`. `assistant::tools(apps, can_write)` leaves
them out for read-only members and `call` refuses them, so MCP and channels follow.

### Preferences
`users.preferences JSONB` with known keys (`language`, `theme`, `time_zone`, `default_space`),
validated on write. The app keeps localStorage as an offline fallback.

## Risks

- Token counts from Ollama can be missing; calls are still counted.
- The limit check and the record are not atomic; two parallel messages may pass a limit by one.
