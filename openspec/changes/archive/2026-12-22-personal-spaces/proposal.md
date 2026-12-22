## Why
Everything in a household was shared. Members want their own space for documents, events and lists,
next to a shared Family space, and the owner needs storage limits that actually hold.

## What Changes
- Documents, folders, events, shopping lists, inbox items and files get an owner: none means the
  Family space, a member means that member's own space.
- Private items are visible only to their owner. Items of a child member are also visible to the
  household owner and admins (supervision).
- Lists take a space filter (All · Mine · Family); create forms take a space; owners of an item
  can move it between spaces.
- Every upload is checked against the quota of its space: the member's quota (or the household
  default) for their own space, the Family quota for the Family space.
- The private calendar feed becomes per member: their own events plus Family events.
- The inbox is personal: items belong to whoever sent them. Bills are filed to Family.
- New `GET /households/current/storage` (owner): size of each space, never content.
- `/me/usage` adds the Family space usage and quota.
- Client: space filter, Mine/Family picker, lock on private items, two calendar tones, storage
  overview in Settings → Members, default space in My account.

## Impact
- Migration `0017_spaces.sql` (owner columns, per-member calendar feeds).
- `homy-core`: new `spaces` module; documents, calendar, shopping, inbox, contacts, files and the
  assistant tools take a `Viewer`.
- Existing data stays in the Family space; inbox items not yet filed move to their sender.
