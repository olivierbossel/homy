## Context
Member controls (previous change) gave each member a policy and a storage quota, but storage was
not yet split. This change adds the split and enforces the quota.

## Decisions
- **One nullable `owner_id` column** per table rather than a separate spaces table: NULL is Family,
  so all existing rows are Family with no backfill, and the predicate is one SQL fragment.
- **`Viewer`** (`homy-core/src/spaces.rs`) is built from the auth context: the member plus the
  children they supervise. `Viewer::sql(col, n)` is `owner IS NULL OR $n IS NULL OR owner = ANY($n)`;
  binding NULL makes the system viewer (jobs, channel watchers) see everything.
- **`Scope`** narrows a list to All, Mine or Family. It always binds both of its parameters, so
  Postgres never sees an unused placeholder.
- **Not visible means 404**, the same answer as a missing item: no leak of what exists.
- **Quota in `files::store`**, the one place every upload passes. Blobs are deduplicated by
  SHA-256 per household, so a space counts each distinct blob once, and re-uploading the same
  content into a space that already holds it is always accepted.
- **Moving an item** moves its file row too, so storage follows the item.
- **Calendar feeds per member**: `calendar_feeds` is keyed by `(household_id, user_id)`; the feed
  renders with that member's viewer and apps.
- **Linked items** (bills, renewals, birthdays) are household data and show in All and Family, not
  in Mine.

## Risks
- Quota checks are not atomic with the insert: two uploads at the same moment can both pass. The
  overshoot is bounded by one upload each, acceptable for a household.
- Money apps and Contacts stay household-wide; access to them is per-member app access.
