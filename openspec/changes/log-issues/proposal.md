## Why
One broken thing can write the same error hundreds of times. Admins and their agents need to know what
is broken, since when, and whether a fix held, and to hear about it without looking.

## What Changes
- Errors are grouped into issues, with how often, since when, in which versions and households.
- Installation admins and their agents mark an issue fixed or ignored and leave notes. A fixed issue
  opens again when it happens in the version that has the fix or a later one.
- Owners see the issues that affect their household, read-only.
- Installation admins get an alert in their linked chats and by email for a new issue, one that came
  back, or a spike; the app shows how many need a look.
- Agents get `logs_issues`, `logs_issue`, `logs_compare` and, for installation admins,
  `logs_update_issue`.

## Impact
- Specs: `logs`.
- Code: `homy-logs` (grouping), `homy-core` (`logs/issues`, `logs/tools`), `homy-api`, migration 0172,
  `packages/core`, `apps/homy`.
