## Why
Families want children to help around the house and learn to handle money. Today Homy has child
profiles but nothing for children to do or own: no chores, no pocket money.

## What Changes
- A new **Chores** app (tenth app, on/off like the others):
  - Parents (the owner and admins) add chores: a title, who does it (a member or anyone), an
    optional reward, and how often (every day, every week, once).
  - Members tick chores for the current period (today, this week, or once). A child's tick waits
    for a parent; a parent says OK (the reward is paid) or "not done". Adults' ticks count at once.
- **Pocket money** for each child:
  - A balance built from entries: allowance, reward, gift, spend, correction.
  - A weekly or monthly allowance, paid on its payday when pocket money is next read.
  - Parents add money and set or stop the allowance; children see their own balance and note what
    they spent. Other adults see no one's pocket money.
- The assistant gets a read-only `chores` tool; Today shows a pill with the chores left.

## Non-goals
- Real money transfers or links to bank accounts.
- Chore rotation between members, streaks or badges.

## Impact
- Migration `0020_chores.sql`; `homy-core/src/apps/chores/`; `routes/apps/chores.rs`.
- Client: `packages/core/src/apps/chores.ts`, `apps/homy/src/apps/chores/`, EN/FR strings.
