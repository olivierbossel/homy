# Rewards: what each person can win, and has won

## Why
A parent can put an amount on a chore, and a child sees it in their pocket money. That is the only thing Homy can
reward: not a task, not a week of brushing teeth, and never with anything but money. A child also has no place that
says what they could still win.

## What Changes
- **Rewards**, a new app. Each member (guests don't) has a page with their balance, what they can win and how far
  they are, and what they have won.
- A prize is money or anything in words: cinema tickets, a holiday. It is chosen when the reward is offered. A prize in
  words is "to receive" until who offered it marks it as given.
- Chores and Todo tasks carry a prize. The app adds challenges (free text, optionally counted), streaks (a chore done
  several times in a row) and goals of the whole family.
- What a child wins waits for a parent, in Rewards or in the Inbox. What an adult wins counts at once.
- Pocket money and allowances move from Chores to Rewards, with their history. Its routes keep their addresses.
- **Changed**: adults win a chore's reward too, and a chore that a parent ticks for a child counts for that child.
- **Fixed**: a chore that was paid, undone and done again was paid twice.

## Impact
- Specs: `rewards` (new), `chores`, `todo`, `inbox`, `apps`.
- Server: `homy-core/src/apps/rewards/`, `routes/apps/rewards.rs`, migration 0220; chores and tasks tell it what is done.
- App: `apps/homy/src/apps/rewards/`, a reward field in the chore and task dialogs, entries in the Inbox.
- Households, and members, with Chores turned off start with Rewards turned off.
