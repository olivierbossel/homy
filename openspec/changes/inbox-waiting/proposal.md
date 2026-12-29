# The Inbox also has what waits elsewhere

## Why
Children's requests and visitors' photos waited on Today, links of children on the Shared page, ticked
chores in Chores, and suggestions inside each document. A member had to look in five places.

## What Changes
- The Inbox also lists: documents, photos and links a child asks to share, chores a child ticked, photos
  visitors sent (one entry per visitor and album), what a document just read could give another app, and
  regular payments not followed yet. Each has its own answers.
- A subscription suggestion can be ignored, by each member.
- Today's own cards for children's requests and visitors' photos leave: its Inbox card shows them.

## Impact
- Specs: inbox, members.
- Server: `inbox/feed.rs`, `approvals.rs` (links), `chores`, `documents/entries.rs`, `subscriptions`,
  migration 0201.
- App: `routes/inbox/`, Today, visitors' photos.
