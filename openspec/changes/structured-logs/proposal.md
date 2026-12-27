## Why
The server only prints lines to its console. When something breaks, neither the admin nor an AI agent
can look back at what happened, to whom and in which app.

## What Changes
- The server keeps what happens in its database: problems, changes, jobs and calls to outside services,
  each with its household, space, member and app.
- What one action causes shares a trace: the request, the jobs it queued and their calls. Every answer
  carries it in `X-Trace-Id`.
- Installation admins read all logs in Installation → Logs. A household's owner reads the household's in
  Household → Logs, without what happens in spaces they don't see.
- Admins choose how long logs are kept (30 days by default) and the space they may take, and can record
  everything for up to 24 hours.
- A page or a trace can be copied as text for an AI agent.

## Non-goals
- Reading logs through MCP, grouped issues, alerts, errors of the app itself: later changes.
- Sending logs to outside services.

## Impact
- Specs: `logs` (new), `instance`.
- Code: new crate `homy-logs`; `homy-jobs`, `homy-core`, `homy-api`; migration 0170; `packages/core`,
  `apps/homy`.
