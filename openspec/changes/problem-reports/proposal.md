## Why
The server's logs don't show what breaks in the app itself: a crash leaves a blank page and nobody knows.
And when something is wrong without an error, only the member who saw it can say so.

## What Changes
- The app collects its crashes and unexpected failures, with the screen, its version and the server's
  trace, and sends them to the logs. They become issues like the server's.
- A screen with ways out replaces the blank page after a crash.
- Members report a problem in their own words, from the user menu, an error message or that screen. The
  report carries what the app did just before, as trace ids.
- Household owners and installation admins read the reports; admins are told about new ones and mark
  them as handled.
- Agents get `logs_reports`. "Copy for an AI agent" on a report includes its timeline and problems.
- Source maps are kept with each release, never served, with a script to read a crash's stack.

## Impact
- Specs: `logs`.
- Code: migration 0173, `homy-core` (`logs/app`, `logs/reports`), `homy-api`, `packages/api-client`,
  `packages/core` (`problems`), `apps/homy`, `scripts/symbolicate.mjs`, Dockerfile, release workflow.
