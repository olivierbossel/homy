## Why
Repeating a test means rebuilding the whole dataset, watching two members means juggling tabs, and
outages of Telegram, WhatsApp or mail can't be tried at all in development.

## What Changes
- The Dev button gains: a page with several members side by side, snapshots of the development
  data, "run now" for digests, mail checks and a test reminder, and simulated outages.
- `pnpm dev:seed` keeps a snapshot of the fresh dataset, named "seeded".

## Non-goals
- Simulated AI outages: AI calls don't go through the fakes.

## Impact
- Specs: `dev-data`. Dev scripts and `apps/homy/src/dev` only.
