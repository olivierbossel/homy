# The Inbox tells what was shared with me

## Why
A member learned that something was shared with them, or that they were in a new space, only by finding it.

## What Changes
- The Inbox says when someone shares an item with the member, when they are added to a space, and when a
  task is given to them. There is nothing to decide: Open, or Got it. A space can be left from there.
- Items shared by one person in one go are one entry.

## Impact
- Specs: inbox.
- Server: `inbox/notices.rs`, `spaces.rs`, `approvals.rs`, moves in Files, `shared_items::named`, migration 0202.
- App: `routes/inbox/`.
